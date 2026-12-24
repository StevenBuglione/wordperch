import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/glass_ink.dart';
import '../ui/reader_sheet.dart';
import 'primary_bar.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

@immutable
class WarmStep {
  const WarmStep.draw(
    this.name,
    Widget Function(BuildContext context, double along) this.sample, {
    this.frames = 1,
  }) : ready = null;
  const WarmStep.run(this.name, Future<bool> Function() this.ready)
    : sample = null,
      frames = 0;
  final String name;
  final int frames;
  final Widget Function(BuildContext context, double along)? sample;
  final Future<bool> Function()? ready;
}

const warmUpSteps = [
  WarmStep.draw('book', _book),
  WarmStep.run('menu', _menu),
  WarmStep.draw('settings', _settings, frames: 3),
];

Future<bool> _menu() async =>
    await dropInk.makeReady(within: const Duration(milliseconds: 24)) == 0;

Widget _settings(BuildContext context, double along) => ColoredBox(
  color: sheetBarrier,
  child: FractionalTranslation(
    translation: Offset(0, .6 * (1 - along)),
    child: settingsBounds(
      const PhoneSettingsPage('Settings', [
        PhoneGroup([
          PhoneRow(
            'Account',
            emphasis: true,
            leading: AccountPortrait('Reader', 58),
            subtitle: 'reader',
          ),
        ], elevated: true),
        PhoneGroup(
          [
            PhoneRow(
              'Theme & text',
              leading: PreferenceIcon('theme', Icons.palette_outlined),
            ),
            PhoneRow(
              'Notifications',
              leading: PreferenceIcon(
                'notifications',
                Icons.notifications_none_rounded,
              ),
            ),
          ],
          indent: 62,
          elevated: true,
        ),
      ], sheet: true),
    ),
  ),
);

Widget _book(BuildContext context, double along) => ClipRRect(
  borderRadius: const BorderRadius.all(Radius.elliptical(18, 14)),
  child: ColoredBox(
    color: Tones.of(context).canvas,
    child: Stack(
      children: [
        Padding(
          padding: const EdgeInsets.all(26),
          child: text(
            'It was a bright cold day, and the lantern by the quay glowed. ' *
                8,
            21,
            book: true,
          ),
        ),
        const Positioned(
          left: 2,
          top: 2,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: Colors.white24,
              shape: BoxShape.circle,
            ),
            child: SizedBox.square(dimension: 24),
          ),
        ),
      ],
    ),
  ),
);
