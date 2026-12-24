import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/hint_ink.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'conversation.dart';
import 'status.dart';

class VoiceIndicator extends StatelessWidget {
  const VoiceIndicator(this.talk, {super.key});
  final Conversation talk;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Semantics(
      liveRegion: true,
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          if (talk.microphoneOpen) ...[
            const WpGlyph(Icons.circle, size: 10, color: Colors.redAccent),
            gap(7),
          ],
          Flexible(
            child: text(
              talk.simulated
                  ? w.voiceSampleListening
                  : talk.continuous
                  ? talk.status(w)
                  : w.studyVoiceMicOn,
              15,
              bold: true,
              align: TextAlign.center,
            ),
          ),
        ],
      ),
    );
  }
}

class VoiceControls extends StatelessWidget {
  VoiceControls(
    this.talk,
    this.draft, {
    required this.send,
    this.singleLine = false,
    this.activity,
    super.key,
  }) : canType = talk.canType,
       canSpeak = talk.canSpeak,
       phase = talk.phase,
       followUp = talk.lines.isNotEmpty;
  final Conversation talk;
  final bool canType, canSpeak, followUp;
  final TalkPhase phase;
  final TextEditingController draft;
  final VoidCallback send;
  final bool singleLine;
  final Widget? activity;

  Widget _live(BuildContext context) {
    final w = context.words;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (talk.answering) ...[
          circle(w.settingsStop, Icons.stop_rounded, talk.interrupt, size: 54),
          gap(10),
        ],
        if (talk.canMute)
          circle(
            w.studyVoiceMute,
            Icons.mic_outlined,
            talk.mute,
            surface: pane(fill: const Color(0xffbe2834)),
            tint: const Color(0xfffefefe),
            size: 54,
          )
        else if (canSpeak)
          circle(
            talk.muted ? w.voiceUnmute : w.studyVoiceSpeak,
            talk.muted ? Icons.mic_off_outlined : Icons.mic_outlined,
            () {
              FocusScope.of(context).unfocus();
              unawaited(talk.speak());
            },
            primary: true,
            size: 54,
          ),
      ],
    );
  }

  Widget? actionFor(BuildContext context) {
    final w = context.words;
    if (talk.continuous && (canSpeak || talk.canMute || talk.answering)) {
      return _live(context);
    }
    if (canSpeak) {
      return circle(
        w.studyVoiceSpeak,
        Icons.mic_outlined,
        () {
          FocusScope.of(context).unfocus();
          unawaited(talk.speak());
        },
        primary: true,
        size: 54,
      );
    }
    if (phase == TalkPhase.listening) {
      return circle(
        w.studyVoiceStopListening,
        Icons.mic_off_outlined,
        talk.interrupt,
        surface: pane(fill: const Color(0xffbe2834)),
        tint: const Color(0xfffefefe),
        size: 54,
      );
    }
    if (phase == TalkPhase.thinking || phase == TalkPhase.answering) {
      return circle(
        w.settingsStop,
        Icons.stop_rounded,
        talk.interrupt,
        primary: true,
        size: 54,
      );
    }
    if (phase == TalkPhase.dropped) {
      return action(
        w.studyVoiceReconnect,
        Icons.refresh_rounded,
        talk.resume,
        primary: true,
      );
    }
    if (phase == TalkPhase.paused) {
      return action(
        w.libraryContinue,
        Icons.play_arrow_rounded,
        talk.resume,
        primary: true,
      );
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final shown = activity;
    if (!canType || shown == null) return _row(context);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Padding(padding: const EdgeInsets.only(bottom: 10), child: shown),
        _row(context),
      ],
    );
  }

  Widget _row(BuildContext context) {
    final control = actionFor(context);
    final w = context.words;
    final tone = Tones.of(context);
    if (!canType) {
      if (activity != null) {
        return Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: GlassSurface(
                radius: onPhone(context, UiCorner.menu, 28),
                child: Container(
                  alignment: Alignment.center,
                  constraints: const BoxConstraints(minHeight: 54),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 14,
                    vertical: 5,
                  ),
                  child: activity,
                ),
              ),
            ),
            gap(10),
            ?control,
          ],
        );
      }
      return Center(child: control ?? const SizedBox(height: 54));
    }
    return ValueListenableBuilder(
      valueListenable: draft,
      builder: (context, value, field) {
        final typing = value.text.trim().isNotEmpty;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: GlassSurface(
                radius: onPhone(context, UiCorner.menu, 28),
                child: field!,
              ),
            ),
            if (typing || control != null) gap(10),
            if (typing)
              circle(
                w.studyVoiceSend,
                Icons.arrow_upward,
                send,
                primary: true,
                size: 54,
              )
            else
              ?control,
          ],
        );
      },
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 54),
        child: TextField(
          controller: draft,
          minLines: 1,
          maxLines: singleLine
              ? 1
              : MediaQuery.textScalerOf(context).scale(17) > 23
              ? 2
              : 3,
          textInputAction: TextInputAction.send,
          onSubmitted: (_) => send(),
          style: type(17, color: tone.ink),
          decoration: InputDecoration(
            isDense: true,
            filled: false,
            contentPadding: EdgeInsets.symmetric(
              horizontal: 19,
              vertical: singleLine ? 8 : 16,
            ),
            hintText: followUp ? w.phoneVoiceReply : w.phoneVoiceType,
            hintStyle: type(17, color: hintInk(context)),
            border: InputBorder.none,
          ),
        ),
      ),
    );
  }
}
