import 'package:flutter/material.dart';

import '../domain/narration.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'panel_row.dart';
import 'voice_choices.dart';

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
  required AlignmentDirectional? origin,
  required double width,
}) {
  if (origin != null) {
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
  return showPanel<T>(
    c,
    Builder(
      builder: (ctx) => Column(
        children: [
          text(title, displayOf(ctx).couch ? 34 : 20, bold: true),
          for (final value in items)
            PanelRow(
              ListTile(
                title: Text(label(value)),
                trailing: selected == value ? const WpGlyph(Icons.check) : null,
                autofocus: selected == value,
                onTap: () => Navigator.pop(ctx, value),
              ),
            ),
        ],
      ),
    ),
  );
}

Future<void> listenSpeed(
  BuildContext c,
  ListenController player, {
  bool anchored = false,
}) async {
  final width = MediaQuery.sizeOf(c).width - 60;
  final strip =
      anchored && width >= 294 && MediaQuery.textScalerOf(c).scale(17) <= 21;
  final rate = strip
      ? await showGlassPopover<double>(
          c,
          dismiss: MaterialLocalizations.of(c).modalBarrierDismissLabel,
          origin: AlignmentDirectional.bottomStart,
          width: width,
          builder: (_) => _RateStrip(player.rate),
        )
      : await _choice<double>(
          c,
          title: c.words.readerGesturesPlaybackSpeed,
          items: listenRates,
          label: _rateLabel,
          selected: player.rate,
          origin: anchored ? AlignmentDirectional.bottomStart : null,
          width: 210,
        );
  if (rate != null && c.mounted && player.rate != rate) player.chooseRate(rate);
}

String _rateLabel(double rate) => '${rate.toStringAsFixed(1)}×';

class _RateStrip extends StatelessWidget {
  const _RateStrip(this.rate);
  final double rate;
  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            for (final value in listenRates)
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
          ),
        ),
      ],
    );
  }
}

GlassMenuItem<VoidCallback> sleepSubmenu(
  BuildContext context,
  ListenController player,
) {
  final w = context.words;
  return GlassMenuItem.submenu(
    w.readerListenSleepTimer,
    Icons.bedtime_outlined,
    [
      for (final value in listenTimers.reversed)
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
  ListenController player, {
  AlignmentDirectional? origin,
}) async {
  final w = c.words;
  final timer = await _choice<int>(
    c,
    title: w.readerListenSleepTimer,
    items: origin == null ? listenTimers : listenTimers.reversed.toList(),
    label: (v) => sleepLabel(v, w),
    selected: player.sleep,
    origin: origin,
    width: 236,
  );
  if (timer != null && c.mounted) player.setTimer(timer);
}

Future<void> listenVoices(
  BuildContext c,
  ListenController player,
  String title,
) async {
  final resume = player.playing;
  player.pause();
  await showPanel<void>(c, VoiceChoices(player, title));
  if (!c.mounted) return;
  player.speaker.stop();
  if (resume &&
      WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
    player.toggle();
  }
}
