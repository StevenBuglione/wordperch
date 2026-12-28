import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/glass_menu.dart';
import 'i18n/language.dart';
import 'listening/heard_book.dart';

String sleepLabel(int v, [ReaderStrings w = const ReaderStrings('en')]) =>
    switch (v) {
      0 => w.commonOff,
      -1 => w.readerListenEndOfChapter,
      60 => w.readerListenHours(1, 1),
      _ => w.readerListenMinutes(v, v),
    };

Future<T?> _choice<T>(
  BuildContext c, {
  required String title,
  required List<T> items,
  required String Function(T) label,
  required T selected,
  required AlignmentDirectional origin,
  required double width,
}) {
  return showGlassMenu<T>(
    c,
    dismiss: MaterialLocalizations.of(c).modalBarrierDismissLabel,
    heading: title,
    origin: origin,
    width: width,
    items: [
      for (final value in items)
        GlassMenuItem(value, label(value), null, checked: selected == value),
    ],
  );
}

GlassMenuItem<VoidCallback> speedSubmenu(
  BuildContext context,
  HeardBook player,
) => GlassMenuItem.submenu(context.words.readerListenSpeed, Icons.speed, [
  for (final value in player.rates)
    GlassMenuItem(
      () => player.chooseRate(value),
      _rateLabel(value),
      null,
      checked: player.rate == value,
    ),
]);

Future<void> listenSpeed(BuildContext c, HeardBook player) async {
  final width = (MediaQuery.sizeOf(c).width - 60).clamp(0.0, 360.0);
  final strip =
      !displayOf(c).couch &&
      width >= 58.8 * player.rates.length &&
      MediaQuery.textScalerOf(c).scale(17) <= 21;
  final rate = strip
      ? await showGlassPopover<double>(
          c,
          dismiss: MaterialLocalizations.of(c).modalBarrierDismissLabel,
          origin: AlignmentDirectional.bottomStart,
          width: width,
          builder: (_) => _RateStrip(player.rates, player.rate),
        )
      : await _choice<double>(
          c,
          title: c.words.readerGesturesPlaybackSpeed,
          items: player.rates,
          label: _rateLabel,
          selected: player.rate,
          origin: AlignmentDirectional.bottomStart,
          width: displayOf(c).couch ? 470 : 210,
        );
  if (rate != null && c.mounted && player.rate != rate) player.chooseRate(rate);
}

String _rateLabel(double rate) =>
    shownWords.figures('${rate.toStringAsFixed(1)}×');

class _RateStrip extends StatelessWidget {
  const _RateStrip(this.rates, this.rate);
  final List<double> rates;
  final double rate;
  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            for (final value in rates)
              Expanded(
                child: Semantics(
                  selected: value == rate,
                  child: Press(
                    _rateLabel(value),
                    () => Navigator.pop(context, value),
                    Container(
                      height: 52,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: value == rate
                            ? ink.withValues(alpha: .18)
                            : null,
                        borderRadius: BorderRadius.circular(18),
                      ),
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: text(
                          _rateLabel(value),
                          17,
                          weight: value == rate
                              ? FontWeight.w700
                              : FontWeight.w500,
                        ),
                      ),
                    ),
                    radius: 18,
                  ),
                ),
              ),
          ],
        ),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: text(
            context.words.readerGesturesPlaybackSpeed,
            14,
            color: muted,
            phone: PhoneText.second,
          ),
        ),
      ],
    );
  }
}

GlassMenuItem<VoidCallback> sleepSubmenu(
  BuildContext context,
  HeardBook player,
) {
  final w = context.words;
  return GlassMenuItem.submenu(
    w.readerListenSleepTimer,
    Icons.bedtime_outlined,
    [
      for (final value in player.timers.reversed)
        GlassMenuItem(
          () => player.setTimer(value),
          sleepLabel(value, w),
          null,
          checked: player.sleep == value,
        ),
    ],
  );
}

Future<void> listenSleep(
  BuildContext c,
  HeardBook player, {
  required AlignmentDirectional origin,
}) async {
  final w = c.words;
  final timer = await _choice<int>(
    c,
    title: w.readerListenSleepTimer,
    items: player.timers.reversed.toList(),
    label: (v) => sleepLabel(v, w),
    selected: player.sleep,
    origin: origin,
    width: 236,
  );
  if (timer != null && c.mounted) player.setTimer(timer);
}
