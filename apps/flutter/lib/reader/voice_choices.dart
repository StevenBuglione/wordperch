import 'package:flutter/material.dart';

import '../kit.dart';
import '../speech/speaker.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'panel_row.dart';

class VoiceChoices extends StatefulWidget {
  const VoiceChoices(this.player, this.title, {this.inline = false, super.key});
  final bool inline;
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
      flat: true,
    );
    if (widget.inline) {
      return Row(
        children: [
          Expanded(
            child: Semantics(
              checked: p.voice == id,
              child: Press(
                name,
                select,
                Container(
                  constraints: const BoxConstraints(minHeight: 52),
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
                            text(name, 16),
                            if (option != null)
                              text(option.language, 14, color: muted),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                radius: 14,
              ),
            ),
          ),
          preview,
        ],
      );
    }
    return PanelRow(
      ListTile(
        title: Text(name),
        autofocus: displayOf(context).couch && p.voice == id,
        selected: p.voice == id,
        subtitle: option == null ? null : Text(option.language),
        leading: p.voice == id
            ? const WpGlyph(Icons.check)
            : const SizedBox.square(dimension: 24),
        trailing: preview,
        onTap: select,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      if (!widget.inline)
        text(
          context.words.settingsSectionVoice,
          displayOf(context).couch ? 34 : 20,
          bold: true,
        ),
      if (message != null) text(message!, 16, color: muted),
      voice(null),
      Pending(
        all,
        (items) => Column(children: [for (final v in items) voice(v)]),
      ),
    ],
  );
}
