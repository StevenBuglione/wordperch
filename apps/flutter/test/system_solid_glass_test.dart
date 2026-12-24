import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_screen_native.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/ui/access_scope.dart';

void main() {
  testWidgets("glass follows the iPhone's Reduce Transparency", (tester) async {
    var wanted = true;
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      PhoneScreen.channel,
      (call) async => call.method == 'wantsSolid' ? wanted : null,
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        PhoneScreen.channel,
        null,
      ),
    );
    final style = DeviceStyle(
      await DeviceStorage({}).isolate(() => ReadingSettings.open(null)),
    );
    var solid = false;
    await tester.pumpWidget(
      MaterialApp(
        home: StyleScope(
          style,
          child: AccessibleInterface(
            Builder(
              builder: (context) {
                solid = AccessScope.opaque(context);
                return const SizedBox();
              },
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(solid, isTrue);

    wanted = false;
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(solid, isFalse);
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));
}
