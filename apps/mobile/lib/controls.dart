import 'localization.dart';
import 'package:flutter/material.dart';
import 'controller.dart';
import 'client_contract.dart';
import 'device_readings.dart';
import 'receipts.dart';
import 'skin.dart';

String controlLabel(String id) {
  final shared = sourceForKey(id) ?? sourceForKey('mobile.$id');
  if (shared != null && !RegExp(r'\{[a-zA-Z]+\}').hasMatch(shared))
    return shared;
  final words = id.replaceAll('_', ' ');
  return words.isEmpty ? id : '${words[0].toUpperCase()}${words.substring(1)}';
}

String controlUnit(dynamic unit) =>
    const {'celsius': '°C', 'percent': '%', 'kelvin': 'K'}[unit] ??
    (unit?.toString() ?? '');

List<UiMessage> numericRangeHints(Json schema) => [
  if (schema['minimum'] case final num min)
    UiMessage('Minimum {value}', {'value': min}),
  if (schema['maximum'] case final num max)
    UiMessage('Maximum {value}', {'value': max}),
  if ((schema['multipleOf'] ?? (schema['type'] == 'integer' ? 1 : null))
      case final num step)
    UiMessage('Step {value}', {'value': step}),
];

String propertyValue(dynamic value, Json property, {String? propertyId}) {
  if (value == null || (value is num && !value.isFinite)) return '—';
  final label = propertyId == null ? null : sourceForKey('$propertyId.$value');
  if (label != null) return label;
  if (const {
    'vendor.midea.refrigerator.details.storage_door_state',
    'vendor.midea.refrigerator.details.freezer_door_state',
    'vendor.midea.refrigerator.details.flexzone_door_state',
  }.contains(propertyId))
    return 'Unknown';
  final text = value is bool ? (value ? 'On' : 'Off') : '$value';
  final unit = controlUnit(property['unit']);
  return '$text${unit.isEmpty
      ? ''
      : ['°C', '%'].contains(unit)
      ? unit
      : ' $unit'}';
}

String? actionUnavailable(
  Json capability,
  Json action, {
  bool trustedApproval = false,
}) {
  if (action['risk'] != 'low' &&
      !(action['risk'] == 'elevated' && trustedApproval))
    return 'Trusted approval is unavailable.';
  final parameters = action['parameters'] as Json;
  final properties = parameters['properties'] as Json? ?? {};
  if (parameters['type'] != 'object') return 'This form is not supported.';
  for (final entry in properties.entries) {
    final schema = entry.value;
    if (schema is! Map ||
        (schema['enum'] is! List &&
            ![
              'number',
              'integer',
              'string',
              'boolean',
            ].contains(schema['type']))) {
      return 'This form is not supported.';
    }
    if (schema['enum'] is List &&
        (schema['enum'] as List).any(
          (v) => v is! num && v is! String && v is! bool,
        )) {
      return 'This form is not supported.';
    }
    // Non-idempotent operations can accept arguments with the same name as
    // read-only observations (for example a cycle's explicit additional option).
    // A setter still must not present a read-only property as editable.
    if (action['idempotency'] == 'set_value' &&
        capability['properties']?[entry.key]?['writable'] == false) {
      return 'This property is read-only.';
    }
  }
  return null;
}

List<dynamic> describedControls(
  HomeController c, {
  Set<String> exclude = const {},
  Set<String> excludeActions = const {},
  Set<String> excludeProperties = const {},
  bool hideUnavailable = false,
  bool includeClimate = false,
}) {
  final result = <dynamic>[];
  for (var i = 0; i < c.capabilities.length; i++) {
    final capability = c.capabilities[i], id = capability['id'] as String;
    // The climate panel and power row already expose these common controls.
    if (id == 'power' || exclude.contains(id)) continue;
    final properties = capability['properties'] as Json;
    final actions = capability['actions'] as Json;
    final extraClimate =
        id == 'climate' &&
        (actions.keys.any((a) => a != 'set') ||
            ((actions['set']?['parameters']?['properties'] as Map?) ?? {}).keys
                .any((p) => !['target_temperature', 'mode'].contains(p)));
    if (id == 'climate' && !extraClimate && !includeClimate) continue;
    final visibleProperties = properties.entries.where(
      (entry) =>
          entry.value['readable'] == true &&
          (entry.value['control_requires_observation'] != true ||
              c.observed('$id.${entry.key}') != null) &&
          !excludeProperties.contains('$id.${entry.key}'),
    );
    String? unavailable(MapEntry<String, dynamic> entry) => actionUnavailable(
      capability,
      entry.value as Json,
      trustedApproval: c.supportsTrustedApproval,
    );
    final visibleActions = actions.entries.where(
      (entry) =>
          !excludeActions.contains('$id.${entry.key}') &&
          !((entry.value['parameters']?['properties'] as Map? ?? {}).keys.any(
            (p) =>
                properties[p]?['control_requires_observation'] == true &&
                c.observed('$id.$p') == null,
          )) &&
          (!hideUnavailable ||
              (c.hasControlAction(id, entry.key) &&
                  unavailable(entry) == null)),
    );
    if (visibleProperties.isEmpty && visibleActions.isEmpty) continue;
    result.add([
      'card',
      controlLabel(id),
      [
        for (final entry in visibleProperties)
          if (entry.value['readable'] == true)
            [
              sourceForKey('$id.${entry.key}') ?? controlLabel(entry.key),
              UiMessage(
                propertyValue(
                  c.observed('$id.${entry.key}'),
                  entry.value as Json,
                  propertyId: '$id.${entry.key}',
                ),
              ),
              null,
              if (c.readingLoading(c.component) &&
                  c.observed('$id.${entry.key}') == null)
                const ReadingValue('—', loading: true),
            ],
        for (final entry in visibleActions)
          [
            controlLabel(entry.key),
            unavailable(entry) ?? (c.busy ? '' : 'Choose values  ›'),
            !c.busy && unavailable(entry) == null
                ? 'control:$i:${Uri.encodeComponent(entry.key)}'
                : null,
          ],
      ],
    ]);
  }
  return result;
}

class CapabilityActionForm extends StatefulWidget {
  const CapabilityActionForm({
    required this.capability,
    required this.action,
    required this.observation,
    required this.onSubmit,
    required this.onCancel,
    required this.error,
    this.onPrepare,
    this.initialSelection = const {},
    super.key,
  });
  final Json capability;
  final Json initialSelection;
  final String action;
  final Json? Function(String) observation;
  final Future<bool> Function(Json) onSubmit;
  final Future<bool> Function(Json, String)? onPrepare;
  final VoidCallback onCancel;
  final Object? Function() error;
  @override
  State<CapabilityActionForm> createState() => _CapabilityActionFormState();
}

class _CapabilityActionFormState extends State<CapabilityActionForm> {
  final fields = <String, TextEditingController>{};
  final selected = <String, dynamic>{};
  final sliderValues = <String, double>{};
  final editedFields = <String>{};
  String? message;
  bool saving = false;
  String? route;
  Json get descriptor => widget.capability['actions'][widget.action] as Json;
  List<String> get transports =>
      (descriptor['transports'] as List? ?? []).cast<String>();
  String? get selectedRoute => transports.length == 1
      ? transports.single
      : transports.contains(route)
      ? route
      : null;
  Json get parameters => descriptor['parameters'] as Json;
  Json get properties => parameters['properties'] as Json? ?? {};
  String parameterLabel(String name) =>
      sourceForKey('${widget.capability['id']}.$name') ?? controlLabel(name);
  @override
  void initState() {
    super.initState();
    for (final entry in widget.initialSelection.entries) {
      final schema = properties[entry.key];
      if (schema is Map<String, dynamic> &&
          schema['enum'] is List &&
          validateValue(entry.value, schema) == null) {
        selected[entry.key] = entry.value;
      }
    }
  }

  @override
  void dispose() {
    for (final field in fields.values) {
      field.dispose();
    }
    super.dispose();
  }

  Future<void> submit() async {
    if (saving) return;
    final args = <String, dynamic>{...selected};
    final required = parameters['required'] as List? ?? [];
    for (final entry in fields.entries) {
      // An optional observed value seeds the editor, without adding a write.
      if (entry.value.text.isEmpty ||
          (!required.contains(entry.key) &&
              !widget.initialSelection.containsKey(entry.key) &&
              !editedFields.contains(entry.key)))
        continue;
      final schema = properties[entry.key] as Json;
      args[entry.key] = ['number', 'integer'].contains(schema['type'])
          ? num.tryParse(entry.value.text)
          : entry.value.text;
    }
    String? error = actionUnavailable(
      widget.capability,
      descriptor,
      trustedApproval: widget.onPrepare != null,
    );
    if (descriptor['risk'] == 'elevated' && selectedRoute == null)
      error ??= 'Choose one explicit connection.';
    for (final name in required) {
      if (!args.containsKey(name)) {
        error ??= localize(
          context,
          UiMessage('Choose {name}.', {
            'name': UiMessage(parameterLabel(name)),
          }),
        );
      }
    }
    if (args.length < (parameters['minProperties'] as num? ?? 0)) {
      error ??= localize(
        context,
        UiMessage('Choose at least {count} value(s).', {
          'count': parameters['minProperties'],
        }),
      );
    }
    for (final entry in args.entries) {
      final problem = validateValue(entry.value, properties[entry.key] as Json);
      if (problem != null)
        error ??=
            '${localize(context, parameterLabel(entry.key))}: ${localize(context, problem)}';
    }
    if (error != null) {
      setState(() => message = error);
      return;
    }
    setState(() {
      saving = true;
      message = null;
    });
    final success = descriptor['risk'] == 'elevated' && widget.onPrepare != null
        ? await widget.onPrepare!(args, selectedRoute!)
        : await widget.onSubmit(args);
    if (!mounted) return;
    setState(() {
      saving = false;
      if (!success)
        message = widget.error() == null
            ? localize(context, 'Operation was not completed.')
            : localizedError(context, widget.error()!);
    });
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      const Copy(
        'Choose only the values to send. Observations remain unchanged until a read.',
      ),
      const SizedBox(height: 16),
      for (final entry in properties.entries)
        parameter(entry.key, entry.value as Json),
      if (properties.isEmpty) const Copy('This action has no parameters.'),
      if (descriptor['idempotency'] == 'non_idempotent')
        const Copy(
          'This action may have lasting effects. An uncertain result must not be blindly repeated.',
        ),
      if (message != null)
        Padding(
          padding: const EdgeInsets.only(bottom: 12),
          child: Semantics(
            liveRegion: true,
            child: Copy(message!, color: const Color(0xff9e3421)),
          ),
        ),
      if (descriptor['risk'] == 'elevated' && widget.onPrepare != null) ...[
        const Copy('Connection · Required', bold: true),
        Wrap(
          spacing: 8,
          children: [
            for (final transport in transports)
              choiceChip(
                label: routeLabel(transport),
                selected: selectedRoute == transport,
                onSelected: (selected) =>
                    setState(() => route = selected ? transport : null),
              ),
          ],
        ),
        const SizedBox(height: 16),
      ],
      Row(
        children: [
          Expanded(
            child: ActionButton(
              descriptor['risk'] == 'elevated' ? 'Review Command' : 'Apply',
              onPressed: saving ? null : submit,
            ),
          ),
          if (saving) ...[
            const SizedBox(width: 12),
            const OperationPulse(size: 20),
          ],
        ],
      ),
      ActionButton(
        'Cancel',
        style: 'secondary',
        onPressed: saving ? null : widget.onCancel,
      ),
    ],
  );

  Widget choiceChip({
    Key? key,
    required String label,
    required bool selected,
    required ValueChanged<bool> onSelected,
  }) {
    final contrast = MediaQuery.highContrastOf(context);
    return ChoiceChip(
      key: key,
      backgroundColor: contrast ? Colors.white : skinOf(context).secondaryColor,
      selectedColor: skinAccent(context),
      disabledColor: selected
          ? skinAccent(context)
          : (contrast ? Colors.white : skinOf(context).secondaryColor),
      side: contrast ? const BorderSide(color: Colors.black) : BorderSide.none,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      showCheckmark: false,
      label: Copy(
        label,
        control: true,
        size: 12,
        color: selected ? Colors.white : ink,
      ),
      selected: selected,
      onSelected: saving ? null : onSelected,
    );
  }

  num? snap(double value, Json schema) {
    final step =
        schema['multipleOf'] as num? ??
        (schema['type'] == 'integer' ? 1 : null);
    if (step == null) return value;
    if (!step.isFinite || step <= 0 || !(value / step).isFinite) return null;
    final lower = schema['minimum'] as num;
    final upper = schema['maximum'] as num;
    final (digits, scale) = decimalParts(step);
    // Multiply decimal coefficients before parsing the value that will be sent.
    num? candidate(int index) =>
        num.tryParse('${BigInt.from(index) * digits}e-$scale');
    final index = (value / step).round();
    final nearest = candidate(index);
    if (nearest == null) return null;
    final next = nearest < lower
        ? candidate(index + 1)
        : nearest > upper
        ? candidate(index - 1)
        : nearest;
    return validateValue(next, schema) == null ? next : null;
  }

  Widget parameter(String name, Json schema) {
    final property = widget.capability['properties']?[name] as Json? ?? {};
    final propertyId = '${widget.capability['id']}.$name';
    final observation = widget.observation(propertyId);
    final observed = observation?['value'];
    final options =
        schema['enum'] as List? ??
        (schema['type'] == 'boolean' ? [true, false] : null);
    final required = (parameters['required'] as List? ?? []).contains(name);
    final numeric = ['number', 'integer'].contains(schema['type']);
    final controller = options == null
        ? fields.putIfAbsent(name, () {
            final initial =
                widget.initialSelection[name] ??
                (numeric && descriptor['idempotency'] == 'set_value'
                    ? observed
                    : null);
            return TextEditingController(
              text: initial != null && validateValue(initial, schema) == null
                  ? '$initial'
                  : '',
            );
          })
        : null;
    final lower = schema['minimum'], upper = schema['maximum'];
    double? sliderValue;
    if (numeric &&
        controller != null &&
        lower is num &&
        lower.isFinite &&
        upper is num &&
        upper.isFinite &&
        (upper - lower).isFinite &&
        upper > lower) {
      final draft = num.tryParse(controller.text);
      if (validateValue(draft, schema) == null) {
        sliderValues[name] = draft!.toDouble();
      }
      sliderValue =
          sliderValues[name] ?? snap(lower.toDouble(), schema)?.toDouble();
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 16),
      child: Surface(
        radius: 18,
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Copy(
              UiMessage('{name} · {requirement}', {
                'name': UiMessage(parameterLabel(name)),
                'requirement': UiMessage(required ? 'Required' : 'Optional'),
              }),
              bold: true,
            ),
            const SizedBox(height: 8),
            Copy(
              UiMessage('Observed: {value}', {
                'value': UiMessage(
                  propertyValue(observed, property, propertyId: propertyId),
                ),
              }),
              size: 12,
              color: muted,
            ),
            if (numeric)
              Copy(
                LiteralText(
                  numericRangeHints(
                    schema,
                  ).map((hint) => localize(context, hint)).join(' · '),
                ),
                size: 12,
                color: muted,
              ),
            const SizedBox(height: 8),
            if (options != null)
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final value in options)
                    choiceChip(
                      key: ValueKey('parameter:$name:$value'),
                      label: propertyValue(value, {}, propertyId: propertyId),
                      selected: selected[name] == value,
                      onSelected: (on) => setState(() {
                        if (on) {
                          selected[name] = value;
                        } else {
                          selected.remove(name);
                        }
                        message = null;
                      }),
                    ),
                ],
              )
            else
              Semantics(
                label: localize(context, parameterLabel(name)),
                child: ValueListenableBuilder<TextEditingValue>(
                  valueListenable: controller!,
                  builder: (context, value, _) => TextField(
                    textAlignVertical: TextAlignVertical.center,
                    key: ValueKey('parameter:$name'),
                    controller: controller,
                    enabled: !saving,
                    textInputAction: TextInputAction.done,
                    keyboardType: numeric
                        ? const TextInputType.numberWithOptions(
                            decimal: true,
                            signed: true,
                          )
                        : TextInputType.text,
                    style: windowFieldTextStyle.copyWith(color: ink),
                    decoration: InputDecoration(
                      filled: true,
                      fillColor: const Color(0xfff8f5ee),
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(14),
                        borderSide: BorderSide.none,
                      ),
                      contentPadding: fieldTextPadding(
                        context,
                        value.text.isEmpty
                            ? localize(
                                context,
                                UiMessage('Enter {name}', {
                                  'name': UiMessage(parameterLabel(name)),
                                }),
                              )
                            : value.text,
                      ),
                      hintText: localize(
                        context,
                        UiMessage('Enter {name}', {
                          'name': UiMessage(parameterLabel(name)),
                        }),
                      ),
                      suffixText: controlUnit(property['unit']),
                    ),
                    onChanged: (_) => setState(() {
                      editedFields.add(name);
                      message = null;
                    }),
                  ),
                ),
              ),
            if (sliderValue != null)
              SliderTheme(
                data: SliderTheme.of(context).copyWith(
                  trackHeight: 5,
                  activeTrackColor: skinAccent(context),
                  inactiveTrackColor: const Color(0xffd5d6cf),
                  thumbShape: const WindowSliderThumb(),
                  padding: const EdgeInsets.symmetric(horizontal: 20),
                  trackShape: const RoundedRectSliderTrackShape(),
                ),
                child: Slider(
                  key: ValueKey('parameter-slider:$name'),
                  value: sliderValue,
                  min: (lower as num).toDouble(),
                  max: (upper as num).toDouble(),
                  semanticFormatterCallback: (v) =>
                      '${localize(context, parameterLabel(name))} $v ${controlUnit(property['unit'])}',
                  onChanged: saving
                      ? null
                      : (value) => setState(() {
                          final next = snap(value, schema);
                          if (next == null) return;
                          editedFields.add(name);
                          controller!.text = next.toString().replaceFirst(
                            RegExp(r'\.0$'),
                            '',
                          );
                          message = null;
                        }),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
