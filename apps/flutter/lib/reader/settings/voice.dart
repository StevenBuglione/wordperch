import 'package:flutter/material.dart';

import '../../domain/narration.dart';
import '../../speech/native_speaker.dart'
    if (dart.library.js_interop) '../../speech/web_speaker.dart';
import '../../speech/speaker.dart';
import '../account_preferences.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../speech_prompt.dart';
import 'heading.dart';
import 'options.dart';

class VoiceSettings extends StatefulWidget {
  const VoiceSettings(this.session, {required this.asks, super.key});
  final LibrarySession session;
  final bool asks;
  @override
  State<VoiceSettings> createState() => _VoiceSettingsState();
}

class _VoiceSettingsState extends State<VoiceSettings> {
  Speaker? speaker;
  bool speaking = false, failed = false;
  int turn = 0;
  @override
  void dispose() {
    speaker?.dispose();
    super.dispose();
  }

  Future<void> play(double rate, String? voice) async {
    final sample = ++turn;
    if (speaking) {
      speaker?.stop();
      setState(() => speaking = false);
      return;
    }
    setState(() => speaking = true);
    bool ok = false;
    try {
      speaker ??= makeSpeaker();
      ok = await speaker!.speak(
        context.words.settingsVoiceSampleText,
        rate,
        voice,
        (_, _) {},
      );
    } on Object catch (_) {}
    if (mounted && sample == turn) {
      setState(() {
        speaking = false;
        failed = !ok;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final rate = listenRates.contains(look.rate) ? look.rate! : 1.0;
    final content = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        OptionGroup(
          title: w.settingsListen,
          note: widget.asks ? w.settingsListenNoteAsk : w.settingsListenNote,
          [
            if (failed)
              Option(
                w.settingsSpeechUnavailable,
                hint: w.settingsSpeechUnavailableNote,
              )
            else
              Option(
                w.settingsVoiceSample,
                trailing: TextButton(
                  onPressed: () => play(rate, look.voice),
                  child: Text(speaking ? w.settingsStop : w.settingsTrySample),
                ),
              ),
            OptionPicker(
              w.settingsSpeed,
              {
                for (final n in listenRates)
                  n: n == 1 ? w.settingsSpeedNormal : '$n×',
              },
              rate,
              (v) => style.change((s) => s.setRate(v)),
            ),
          ],
        ),
        if (widget.asks) const SpeechAvailability(),
      ],
    );
    if (widget.asks && !widget.session.api.isDisplay) {
      return SyncedPreferences(widget.session, voice: content);
    }
    return PreferencePage(
      widget.asks ? w.settingsSectionVoiceAsk : w.settingsSectionVoice,
      SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          16,
          16,
          16,
          16 +
              (displayOf(context).mobile
                  ? MediaQuery.paddingOf(context).bottom
                  : 0),
        ),
        child: content,
      ),
    );
  }
}
