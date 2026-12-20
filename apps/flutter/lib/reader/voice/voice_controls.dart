import 'dart:async';

import 'package:flutter/material.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import 'conversation.dart';

class VoiceControls extends StatelessWidget {
  const VoiceControls(
    this.talk,
    this.draft, {
    required this.send,
    this.singleLine = false,
    super.key,
  });
  final Conversation talk;
  final TextEditingController draft;
  final VoidCallback send;
  final bool singleLine;

  Widget? actionFor(BuildContext context) {
    final w = context.words;
    if (talk.canSpeak) {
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
    if (talk.phase == TalkPhase.listening) {
      return circle(
        w.studyVoiceStopListening,
        Icons.mic_off_outlined,
        talk.interrupt,
        surface: pane(fill: const Color(0xffbe2834)),
        tint: const Color(0xfffefefe),
        size: 54,
      );
    }
    if (talk.answering) {
      return circle(
        w.settingsStop,
        Icons.stop_rounded,
        talk.interrupt,
        primary: true,
        size: 54,
      );
    }
    if (talk.phase == TalkPhase.dropped) {
      return action(
        w.studyVoiceReconnect,
        Icons.refresh_rounded,
        talk.resume,
        primary: true,
      );
    }
    if (talk.phase == TalkPhase.paused) {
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
    final control = actionFor(context);
    final w = context.words;
    final tone = Tones.of(context);
    if (!talk.canType) {
      return Center(child: control ?? const SizedBox(height: 54));
    }
    return ValueListenableBuilder(
      valueListenable: draft,
      builder: (context, value, field) {
        final typing = value.text.trim().isNotEmpty;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(child: GlassSurface(radius: 28, child: field!)),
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
            hintText: talk.lines.isEmpty ? w.phoneVoiceType : w.phoneVoiceReply,
            hintStyle: type(17, color: tone.secondary),
            border: InputBorder.none,
          ),
        ),
      ),
    );
  }
}
