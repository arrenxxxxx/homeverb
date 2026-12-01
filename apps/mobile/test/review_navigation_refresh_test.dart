import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:homeverb_mobile/controller.dart';
import 'package:homeverb_mobile/main.dart';
import 'package:homeverb_mobile/screens.dart';

import 'dart:async';
import 'state_refresh_test.dart' show RefreshFixture;
import 'accounts_test.dart' show AccountPreferences;
import 'device_opening_test.dart' show OpeningClient, deviceA;
import 'interaction_fixture.dart';

void main() {
  testWidgets(
    'root tabs reset history, preserve active work on reselect, and release system Back',
    (tester) async {
      final core = RefreshFixture();
      final c = HomeController(core, AccountPreferences());
      final key = GlobalKey<NativeAppState>();
      await tester.pumpWidget(
        NativeApp(
          key: key,
          catalog: (await tester.runAsync(ScreenCatalog.load))!,
          controller: c,
        ),
      );
      await tester.pumpAndSettle();
      final app = key.currentState!;
      for (final tab in ['Settings', 'Platforms', 'Devices']) {
        await app.action(tab);
        await tester.pumpAndSettle();
        expect(app.history, isEmpty);
        expect(await app.navigator.currentState!.maybePop(), isFalse);
      }
      final cached = c.snapshots[core.device['id']];
      expect(cached?['from_cache'], isTrue);
      core.liveGate = Completer<void>();
      core.calls.clear();
      final refresh = tester
          .widget<RefreshIndicator>(find.byType(RefreshIndicator))
          .onRefresh();
      await tester.pump();
      final epoch = c.controlEpoch, cancellations = core.cancellations;
      await app.action('Devices');
      expect(c.controlEpoch, epoch);
      expect(core.cancellations, cancellations);
      expect(app.homeRefreshing, isTrue);
      expect(find.text('Refreshing devices…'), findsWidgets);
      await app.action('room:Unassigned');
      await tester.pump();
      expect(c.filter, 'Unassigned');
      expect(app.homeRefreshing, isFalse);
      expect(find.text('Refreshing devices…'), findsNothing);
      expect(core.cancellations, cancellations + 1);
      core.liveGate!.complete();
      await refresh;
      await tester.pumpAndSettle();
      expect(core.liveReads, hasLength(1));
      expect(c.snapshots[core.device['id']], same(cached));
      expect(app.homeRefreshFailure, isNull);
      await app.action('Search');
      await tester.pumpAndSettle();
      expect(app.history, ['D01']);
      expect(await app.navigator.currentState!.maybePop(), isTrue);
      await tester.pumpAndSettle();
      expect(app.id, 'D01');
      expect(app.history, isEmpty);
      await tester.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'opening a card during manual refresh enters immediately and drains',
    (tester) async {
      final inner = await InteractionFixture.open();
      final core = OpeningClient(inner);
      final controller = HomeController(core, AccountPreferences());
      final app = GlobalKey<NativeAppState>();
      final catalog = (await tester.runAsync(ScreenCatalog.load))!;
      await tester.pumpWidget(
        NativeApp(key: app, catalog: catalog, controller: controller),
      );
      await tester.pumpAndSettle();
      final gate = inner.hold(deviceA, 'fridge');
      final refresh = app.currentState!.action('Refresh State');
      await tester.pump();
      expect(inner.activeReads, 1);
      await tester.tap(find.text('Opening fridge A').first);
      await tester.pump();
      expect(app.currentState!.id, anyOf('C01', 'C08'));
      expect(inner.activeReads, 1);
      expect(inner.maxActiveReads, 1);
      gate.complete();
      await refresh;
      await tester.pumpAndSettle();
      expect(controller.selectedDevice, deviceA);
      expect(inner.maxActiveReads, 1);
      await tester.pumpWidget(const SizedBox());
    },
  );
}
