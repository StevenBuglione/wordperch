import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../speech/speaker.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'listen_controller.dart';

class VoiceChoices extends StatefulWidget {
  const VoiceChoices(this.player, this.title, {super.key});
  final ListenController player;
  final String title;
  @override
  State<VoiceChoices> createState() => _VoicesState();
}

class _VoicesState extends State<VoiceChoices> {
  late final all = widget.player.speaker.voices();
  int example = 0;
  String? speaking;
  String? message;
  Widget voice(SpeechVoice? option) {
    final id = option?.id;
    final p = widget.player;
    final name = option?.name ?? 'Device default';
    final active = speaking == name;
    void select() {
      example++;
      p.chooseVoice(id);
      Navigator.pop(context);
    }

    final preview = circle(
      active ? 'Stop preview $name' : 'Preview $name',
      active ? Icons.stop_rounded : Icons.volume_up_outlined,
      () async {
        final turn = ++example;
        if (active) {
          p.speaker.stop();
          setState(() => speaking = null);
          return;
        }
        setState(() {
          message = null;
          speaking = name;
        });
        final ok = await p.speaker.speak(
          'You’re listening to ${widget.title}.',
          p.rate,
          id,
          (_, _) {},
        );
        if (mounted && turn == example) {
          setState(() {
            speaking = null;
            message = ok ? null : 'Couldn’t play this voice.';
          });
        }
      },
      size: displayOf(context).couch ? 70 : 44,
      flat: true,
    );
    final tv = displayOf(context).couch;
    return Row(
      children: [
        Expanded(
          child: Semantics(
            checked: p.voice == id,
            child: Press(
              name,
              select,
              Container(
                constraints: BoxConstraints(minHeight: tv ? 74 : 52),
                padding: const EdgeInsets.fromLTRB(8, 6, 4, 6),
                child: Row(
                  spacing: 8,
                  children: [
                    SizedBox.square(
                      dimension: 19,
                      child: p.voice == id
                          ? const WpGlyph(Icons.check, size: 19)
                          : null,
                    ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(name, tv ? 26 : 16),
                          if (option != null)
                            text(option.language, tv ? 22 : 14, color: muted),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              first: tv && option == null,
              radius: 14,
            ),
          ),
        ),
        preview,
      ],
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      if (message != null) text(message!, 16, color: muted),
      voice(null),
      Pending(
        all,
        (items) => Column(children: [for (final v in items) voice(v)]),
      ),
    ],
  );
}
