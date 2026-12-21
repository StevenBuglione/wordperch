import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../speech/dictation.dart';
import '../ui/phone_composer.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/phone_rows.dart';

class SpeechPrompt extends StatefulWidget {
  const SpeechPrompt(
    this.label,
    this.accept, {
    this.first = false,
    this.waveform = false,
    this.inComposer = false,
    this.tv = false,
    super.key,
  });
  final String label;
  final ValueChanged<String> accept;
  final bool tv, first, waveform, inComposer;
  @override
  State<SpeechPrompt> createState() => _SpeechPromptState();
}

class _SpeechPromptState extends State<SpeechPrompt> {
  final speech = Dictation();
  late final available = speech.available();
  bool active = false;
  Future<void> hear() async {
    if (active) return;
    active = true;
    try {
      final line = (await speech.listen())?.trim();
      if (mounted &&
          line != null &&
          line.isNotEmpty &&
          ModalRoute.isCurrentOf(context) != false) {
        widget.accept(line);
      }
    } finally {
      active = false;
    }
  }

  @override
  void dispose() {
    speech.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<bool>(
    future: available,
    builder: (context, s) => s.data != true
        ? const SizedBox.shrink()
        : widget.inComposer
        ? ComposerButton(widget.label, Icons.mic_none, hear)
        : circle(
            widget.label,
            widget.waveform ? Icons.graphic_eq : Icons.mic_none,
            hear,
            first: widget.first,
            size: widget.tv ? 62 : 46,
            flat: true,
          ),
  );
}

class SpeechAvailability extends StatefulWidget {
  const SpeechAvailability({super.key});
  @override
  State<SpeechAvailability> createState() => _SpeechAvailabilityState();
}

class _SpeechAvailabilityState extends State<SpeechAvailability> {
  late final available = Dictation().available();
  @override
  Widget build(BuildContext context) => FutureBuilder<bool>(
    future: available,
    builder: (context, s) {
      final w = context.words;
      final ready = s.data == true;
      if (displayOf(context).mobile) {
        return PhoneGroup(
          [
            PhoneRow(
              w.settingsSpeakQuestion,
              value: ready ? w.settingsMicReady : w.settingsTypeInstead,
            ),
          ],
          footer: ready ? w.settingsSpeakQuestionNote : w.settingsNoSpeechInput,
        );
      }
      return ListTile(
        leading: const WpGlyph(Icons.mic_none),
        title: Text(w.settingsSpeakQuestion),
        subtitle: Text(
          [
            ready ? w.settingsMicReady : w.settingsTypeInstead,
            ready ? w.settingsSpeakQuestionNote : w.settingsNoSpeechInput,
          ].join(' · '),
        ),
      );
    },
  );
}
