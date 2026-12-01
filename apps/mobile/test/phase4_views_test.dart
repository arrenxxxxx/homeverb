import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:homeverb_mobile/blocks.dart';
import 'package:homeverb_mobile/controller.dart';
import 'package:homeverb_mobile/localization.dart';
import 'package:homeverb_mobile/main.dart';
import 'package:homeverb_mobile/native_client.dart';
import 'package:homeverb_mobile/preferences.dart';
import 'package:homeverb_mobile/screens.dart' hide Json;
import 'package:homeverb_mobile/skin.dart';

import 'controls_test.dart' show ControlsFixture, capability, setter;
import 'organization_test.dart' show OrganizationFixture;

const dishwasher = 'vendor.midea.dishwasher';

class SavedCardsFixture extends OrganizationFixture {
  SavedCardsFixture() {
    cards = [
      card('fridge', 'Kitchen refrigerator', 'other', [
        {
          'id': 'fridge',
          'capabilities': ['climate'],
        },
        {
          'id': 'freezer',
          'capabilities': ['climate'],
        },
        {
          'id': 'flexzone',
          'capabilities': ['climate'],
        },
      ]),
      card('wash', 'Kitchen dishwasher', 'other', [
        {
          'id': 'main',
          'capabilities': [dishwasher],
        },
      ]),
      card('hidden', 'Kitchen fan', 'other', [
        {
          'id': 'main',
          'capabilities': ['fan'],
        },
      ]),
      card('lamp', 'Study light', 'room', [
        {
          'id': 'main',
          'capabilities': ['power'],
        },
      ]),
      card('unsupported', 'Unmapped model', 'room', [
        {
          'id': 'main',
          'capabilities': ['sensor'],
        },
      ]),
    ];
    cards.last['device']['support_status'] = 'unsupported';
  }

  static Json card(String id, String alias, String room, List<Json> parts) => {
    'device': {
      'id': id,
      'model': 'Fixture',
      'alias': alias,
      'components': parts,
      'connections': [
        {'id': 'fixture-lan', 'transport': 'lan'},
      ],
    },
    'preferences': {'room_id': room},
  };

  @override
  Future<dynamic> call(String method, [Json fields = const {}]) async {
    switch (method) {
      case 'describe_device':
        calls.add({'method': method, ...fields});
        return {
          'device': cards.singleWhere(
            (v) => v['device']['id'] == fields['device'],
          )['device'],
          'capabilities': [
            capability('power', {}, {
              'set': setter(
                {
                  'state': {
                    'type': 'boolean',
                    'enum': [true],
                  },
                },
                required: ['state'],
              ),
            }),
          ],
        };
      case 'read_state':
        calls.add({'method': method, ...fields});
        if (fields['cached'] != true) {
          throw NativeFailure('NETWORK_UNAVAILABLE', 'Fixture refresh failed.');
        }
        final values = switch ((fields['device'], fields['component'])) {
          ('fridge', 'fridge') => {'climate.target_temperature': 4},
          ('fridge', 'freezer') => {'climate.current_temperature': -18},
          ('wash', 'main') => {
            '$dishwasher.mode': 'eco_wash',
            '$dishwasher.work_status': 'work',
            '$dishwasher.remaining_minutes': 42,
          },
          _ => throw NativeFailure('CACHE_MISS', 'No saved fixture reading.'),
        };
        return {
          'device_id': fields['device'],
          'component_id': fields['component'],
          'from_cache': true,
          'observations': {
            for (final entry in values.entries)
              entry.key: {'value': entry.value},
          },
        };
      default:
        return super.call(method, fields);
    }
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late ScreenCatalog catalog;
  setUpAll(() async => catalog = await ScreenCatalog.load());

  Future<void> mount(
    WidgetTester tester,
    HomeController c,
    GlobalKey<NativeAppState> app,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    await tester.pumpWidget(
      TranslationProvider(
        child: NativeApp(key: app, catalog: catalog, controller: c),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('Home restores multi-zone and non-power caches on startup', (
    tester,
  ) async {
    final core = SavedCardsFixture();
    final c = HomeController(core, LocalPreferences.memory());
    final app = GlobalKey<NativeAppState>();
    await mount(tester, c, app);
    expect(find.text('4°C'), findsOneWidget);
    expect(find.textContaining('Freezer current -18°C'), findsOneWidget);
    expect(find.text('Eco wash'), findsOneWidget);
    expect(find.text('Washing · 42 min'), findsOneWidget);
    final reads = core.calls.where((call) => call['method'] == 'read_state');
    expect(reads.every((call) => call['cached'] == true), isTrue);
    expect(reads.map((call) => (call['device'], call['component'])), [
      ('fridge', 'fridge'),
      ('fridge', 'freezer'),
      ('fridge', 'flexzone'),
      ('wash', 'main'),
      ('hidden', 'main'),
      ('lamp', 'main'),
    ]);
    expect(c.cardPowerChoices('fridge'), isEmpty);
    expect(c.cardPowerChoices('wash'), isEmpty);
    expect(c.error, isNull);
  });

  testWidgets(
    'Search spans rooms, keeps Home filter and places the error toast at the bottom',
    (tester) async {
      final core = SavedCardsFixture();
      final prefs = LocalPreferences.memory();
      await prefs.setDeviceVisible('hidden', false);
      final c = HomeController(core, prefs)..filter = 'room';
      final app = GlobalKey<NativeAppState>();
      await mount(tester, c, app);
      expect(find.text('Kitchen dishwasher'), findsNothing);
      await tester.tap(find.byTooltip('Search'));
      await tester.pumpAndSettle();
      final search = find.byKey(const ValueKey('field:Search devices'));
      final field = tester.widget<TextField>(search);
      expect(field.autofocus, isTrue);
      expect(field.textInputAction, TextInputAction.search);
      expect(field.decoration?.hintText, 'Search by name');
      expect(tester.testTextInput.isVisible, isTrue);
      expect(find.byTooltip('Clear search'), findsNothing);
      await tester.enterText(search, 'Kitchen');
      await tester.pumpAndSettle();
      expect(find.text('Kitchen refrigerator'), findsOneWidget);
      expect(find.text('Kitchen dishwasher'), findsOneWidget);
      expect(find.text('Kitchen fan'), findsNothing);
      expect(find.text('Study light'), findsNothing);
      expect(find.byTooltip('Clear search'), findsOneWidget);
      await tester.testTextInput.receiveAction(TextInputAction.search);
      await tester.pumpAndSettle();
      expect(tester.testTextInput.isVisible, isFalse);
      await app.currentState!.action('Refresh State');
      await tester.pump();
      expect(
        (tester.widget<SnackBar>(find.byType(SnackBar)).margin as EdgeInsets)
            .bottom,
        16,
      );
      expect(
        core.calls
            .where((v) => v['cached'] == false)
            .map((v) => v['device'])
            .toSet(),
        {'fridge', 'wash'},
      );
      await tester.tap(find.byTooltip('Back'));
      await tester.pumpAndSettle();
      expect(c.filter, 'room');
      expect(find.text('Study light'), findsOneWidget);
      expect(find.text('Kitchen dishwasher'), findsNothing);
    },
  );

  testWidgets(
    'Batch lists only eligible visible devices for the chosen power action',
    (tester) async {
      final core = SavedCardsFixture();
      final c = HomeController(core, LocalPreferences.memory());
      final app = GlobalKey<NativeAppState>();
      await mount(tester, c, app);
      await app.currentState!.action('Select Devices');
      await tester.pumpAndSettle();
      final lamp = find.byKey(const ValueKey('select-device:lamp'));
      final apply = find.widgetWithText(
        ActionButton,
        'Apply to Selected Devices',
      );
      expect(lamp, findsOneWidget);
      expect(find.byKey(const ValueKey('select-device:wash')), findsNothing);
      expect(find.byKey(const ValueKey('select-device:fridge')), findsNothing);
      expect(tester.widget<ActionButton>(apply).onPressed, isNull);
      await tester.tap(lamp);
      await tester.pumpAndSettle();
      expect(tester.widget<ActionButton>(apply).onPressed, isNotNull);
      await tester.tap(find.text('Turn off'));
      await tester.pumpAndSettle();
      expect(lamp, findsNothing);
      expect(c.selection, isEmpty);
      expect(tester.widget<ActionButton>(apply).onPressed, isNull);
      expect(
        core.calls.where((call) => call['method'] == 'plan_batch'),
        isEmpty,
      );
    },
  );

  testWidgets(
    'Device info and settings show the appliance and language names',
    (tester) async {
      final core = ControlsFixture();
      final prefs = LocalPreferences.memory()..values['locale'] = 'en-US';
      final c = HomeController(core, prefs);
      final app = GlobalKey<NativeAppState>();
      await mount(tester, c, app);
      await c.selectDevice(core.device['id']);
      await app.currentState!.go('D06');
      await tester.pumpAndSettle();
      expect(
        tester
            .widgetList<Image>(find.byType(Image))
            .map((image) => image.image),
        contains(const AssetImage('assets/lamp.png')),
      );
      await app.currentState!.go('S01');
      await tester.pumpAndSettle();
      expect(find.text('English (United States)'), findsOneWidget);
      expect(find.text('en-US'), findsNothing);
    },
  );

  testWidgets('Wrapped status title and body reflow on a narrow page', (
    tester,
  ) async {
    const title = 'A longer status title that wraps onto multiple lines';
    const body =
        'A longer explanation that stays below the entire title and fits inside the banner.';
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 240,
            child: Blocks(
              [
                ['status', title, body, 'warning'],
              ],
              onAction: (_) {},
              fields: {},
              choices: {},
              values: {},
            ),
          ),
        ),
      ),
    );
    final titleText = find.text(title);
    final bodyText = find.text(body);
    expect(tester.getSize(titleText).height, greaterThan(28));
    expect(
      tester.getTopLeft(bodyText).dy,
      greaterThan(tester.getBottomLeft(titleText).dy),
    );
    final panel = find
        .ancestor(of: bodyText, matching: find.byType(Container))
        .first;
    expect(
      tester.getRect(panel).contains(tester.getBottomLeft(bodyText)),
      isTrue,
    );
  });
}
