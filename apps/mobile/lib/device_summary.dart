import 'package:flutter/material.dart';

import 'client_contract.dart';
import 'controls.dart';
import 'localization.dart';

/// Card copy is derived from saved observations, never from requested values.
/// It neither infers connectivity nor changes a device's control permissions.
({Object value, Object caption}) deviceSummary(
  BuildContext context,
  Json device,
  Json? Function(String component) snapshotFor,
) {
  final parts = (device['components'] as List? ?? []).cast<Json>();
  dynamic observed(String component, String property) =>
      snapshotFor(component)?['observations']?[property]?['value'];
  String temperature(dynamic value) => value is num && value.isFinite
      ? '${value.toString().replaceFirst(RegExp(r'\.0$'), '')}°C'
      : '—';
  String label(Object value) => localize(context, value);
  final climateParts = parts
      .where(
        (part) => (part['capabilities'] as List? ?? []).contains('climate'),
      )
      .toList();
  final hasZones =
      climateParts.length > 1 ||
      climateParts.any((part) => ['fridge', 'freezer'].contains(part['id']));
  if (hasZones) {
    final zones = <String>[];
    String firstValue = '—';
    for (final part in climateParts) {
      final id = part['id'] as String;
      final target = observed(id, 'climate.target_temperature');
      final current = observed(id, 'climate.current_temperature');
      final missing = target == null && current == null;
      final useCurrent = target == null && current != null;
      final formatted = temperature(useCurrent ? current : target);
      if (zones.isEmpty) firstValue = formatted;
      if (missing) {
        final name = label(UiMessage(controlLabel(id)));
        zones.add(zones.isEmpty ? name : '$name —');
        continue;
      }
      zones.add(
        label(
          UiMessage(
            zones.isEmpty
                ? (useCurrent ? '{component} current' : '{component} target')
                : (useCurrent
                      ? '{component} current {value}'
                      : '{component} target {value}'),
            {
              'component': UiMessage(controlLabel(id)),
              'value': temperature(useCurrent ? current : target),
            },
          ),
        ),
      );
    }
    return (value: firstValue, caption: LiteralText(zones.join(' · ')));
  }
  for (final part in parts) {
    final id = part['id'] as String;
    final capabilities = (part['capabilities'] as List? ?? []).cast<String>();
    final dishwasher = capabilities
        .where((cap) => cap.endsWith('.dishwasher'))
        .firstOrNull;
    if (dishwasher != null) {
      final hasDetails = capabilities.contains('$dishwasher.details');
      dynamic detail(String key) =>
          hasDetails ? observed(id, '$dishwasher.details.$key') : null;
      final program = detail('program') ?? observed(id, '$dishwasher.mode');
      final phase =
          detail('cycle_state') ?? observed(id, '$dishwasher.work_status');
      final minutes =
          detail('remaining_minutes') ??
          observed(id, '$dishwasher.remaining_minutes');
      final estimate = detail('estimated_minutes');
      String known(String property, dynamic value) {
        if (value == null) return '—';
        final detailKey = property == 'work_status' ? 'cycle_state' : property;
        return label(
          UiMessage(
            (detail(detailKey) != null
                    ? sourceForKey('$dishwasher.details.$detailKey.$value')
                    : null) ??
                sourceForKey('$dishwasher.$property.$value') ??
                (property == 'program'
                    ? sourceForKey('$dishwasher.mode.$value')
                    : null) ??
                'Unknown',
          ),
        );
      }

      final details = <String>[
        if (phase != null) known('work_status', phase),
        if (phase == 'power_on' &&
            estimate is num &&
            estimate.isFinite &&
            estimate >= 0)
          label(UiMessage('Estimated {value} min', {'value': estimate}))
        else if (minutes is num &&
            minutes.isFinite &&
            minutes >= 0 &&
            !(phase == 'power_off' && minutes == 0))
          label(UiMessage('{value} min', {'value': minutes})),
      ];
      return (
        value: LiteralText(known('program', program)),
        caption: details.isEmpty ? '—' : LiteralText(details.join(' · ')),
      );
    }
  }
  if (climateParts.length == 1) {
    final id = climateParts.single['id'] as String;
    final mode = observed(id, 'climate.mode');
    return (
      value: temperature(observed(id, 'climate.target_temperature')),
      caption: mode == null
          ? '—'
          : UiMessage(sourceForKey('climate.mode.$mode') ?? 'Unknown'),
    );
  }
  // Prefer the primary reading for common capability families, then another
  // observed scalar from a declared capability. Power is already on some cards.
  const preferred = [
    'light.brightness',
    'fan.speed',
    'media.playback_state',
    'media.volume',
    'sensor.temperature',
    'sensor.humidity',
  ];
  final readings = <String, Object>{};
  for (final part in parts) {
    final observations =
        snapshotFor(part['id'] as String)?['observations'] as Map? ?? {};
    final capabilities = (part['capabilities'] as List? ?? []).cast<String>();
    for (final entry in observations.entries) {
      final key = entry.key as String;
      final separator = key.lastIndexOf('.');
      if (separator < 0 || !capabilities.contains(key.substring(0, separator)))
        continue;
      final value = entry.value?['value'];
      if (value is bool ||
          (value is num && value.isFinite) ||
          (value is String && sourceForKey('$key.$value') != null)) {
        readings.putIfAbsent(key, () => value as Object);
      }
    }
  }
  final property = [
    ...preferred,
    ...readings.keys.where((key) => key != 'power.state'),
    'power.state',
  ].where(readings.containsKey).firstOrNull;
  if (property != null) {
    return (
      value: UiMessage(
        propertyValue(readings[property], {}, propertyId: property),
      ),
      caption: UiMessage(
        sourceForKey(property) ?? controlLabel(property.split('.').last),
      ),
    );
  }
  return (value: '—', caption: '');
}
