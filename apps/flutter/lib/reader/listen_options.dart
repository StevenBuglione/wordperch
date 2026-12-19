import '../ui/wp_glyph.dart';
import 'i18n/language.dart';

import 'package:flutter/material.dart';

import '../domain/narration.dart';
import '../kit.dart';
import '../speech/speaker.dart';
import 'components.dart';
import 'listen_controller.dart';

String sleepLabel(int v) => switch (v) {
  0 => 'Off',
  -1 => 'End of chapter',
  60 => '1 hour',
  _ => '$v minutes',
};

Future<void> listenSpeed(BuildContext c, ListenController player) async {
  final rate = await showPanel<double>(
    c,
    Builder(
      builder: (ctx) => Column(
        children: [
          text(c.words.readerGesturesPlaybackSpeed, 20, bold: true),
          for (final v in listenRates)
            ListTile(
              title: Text('${v.toStringAsFixed(1)}×'),
              trailing: player.rate == v ? const WpGlyph(Icons.check) : null,
              autofocus: player.rate == v,
              onTap: () => Navigator.pop(ctx, v),
            ),
        ],
      ),
    ),
  );
  if (rate != null && c.mounted) player.chooseRate(rate);
}

Future<void> listenSleep(BuildContext c, ListenController player) async {
  final timer = await showPanel<int>(
    c,
    Builder(
      builder: (ctx) => Column(
        children: [
          text(c.words.readerListenSleepTimer, 20, bold: true),
          for (final v in listenTimers)
            ListTile(
              title: Text(sleepLabel(v)),
              trailing: player.sleep == v ? const WpGlyph(Icons.check) : null,
              autofocus: player.sleep == v,
              onTap: () => Navigator.pop(ctx, v),
            ),
        ],
      ),
    ),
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
  await showPanel<void>(c, _Voices(player, title));
  if (!c.mounted) return;
  player.speaker.stop();
  if (resume &&
      WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
    player.toggle();
  }
}

class _Voices extends StatefulWidget {
  const _Voices(this.player, this.title);
  final ListenController player;
  final String title;
  @override
  State<_Voices> createState() => _VoicesState();
}

class _VoicesState extends State<_Voices> {
  late final all = widget.player.speaker.voices();
  int example = 0;
  String? message;
  Widget voice(SpeechVoice? option) {
    final id = option?.id;
    final p = widget.player;
    final name = option?.name ?? 'Device default';
    return ListTile(
      title: Text(name),
      selected: p.voice == id,
      subtitle: option == null ? null : Text(option.language),
      leading: p.voice == id
          ? const WpGlyph(Icons.check)
          : const SizedBox.square(dimension: 24),
      trailing: circle('Preview $name', Icons.volume_up_outlined, () async {
        final turn = ++example;
        final ok = await p.speaker.speak(
          'You’re listening to ${widget.title}.',
          p.rate,
          id,
          (_, _) {},
        );
        if (mounted && turn == example) {
          setState(() => message = ok ? null : 'Couldn’t play this voice.');
        }
      }, flat: true),
      onTap: () {
        example++;
        p.chooseVoice(id);
        Navigator.pop(context);
      },
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      text(context.words.settingsSectionVoice, 20, bold: true),
      if (message != null) text(message!, 16, color: muted),
      voice(null),
      Pending(
        all,
        (items) => Column(children: [for (final v in items) voice(v)]),
      ),
    ],
  );
}
