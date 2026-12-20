import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'conversation.dart';
import 'voice_controls.dart';
import 'wave.dart';

Future<void> showPhoneTalk(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  Widget content,
) => showModalBottomSheet<void>(
  context: context,
  useSafeArea: true,
  isScrollControlled: true,
  showDragHandle: false,
  constraints: readingSheetConstraints(context),
  barrierColor: AccessScope.opaque(context)
      ? Tones.of(context).canvas
      : Colors.black54,
  sheetAnimationStyle: AnimationStyle(
    duration: motion(context, 335),
    reverseDuration: motion(context, 255),
  ),
  shape: const RoundedRectangleBorder(
    borderRadius: BorderRadius.vertical(top: Radius.circular(32)),
  ),
  clipBehavior: Clip.antiAlias,
  builder: (c) => FractionallySizedBox(
    heightFactor: displayOf(c).portraitTablet
        ? .79
        : displayOf(c).landscapeTablet
        ? .9
        : .99,
    child: BookLight(
      session,
      book,
      SafeArea(
        top: false,
        child: Padding(
          padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(c).bottom),
          child: content,
        ),
      ),
      dim: .34,
      immersive: true,
    ),
  ),
);

class PhoneTalk extends StatelessWidget {
  const PhoneTalk(
    this.talk,
    this.heading,
    this.draft, {
    required this.finish,
    required this.send,
    required this.jacket,
    super.key,
  });
  final Conversation talk;
  final String heading;
  final TextEditingController draft;
  final VoidCallback finish, send;
  final Widget jacket;

  String status(BuildContext context) {
    final w = context.words;
    return switch (talk.phase) {
      TalkPhase.connecting => w.studyVoiceConnecting(talk.account),
      TalkPhase.ready =>
        talk.lines.isEmpty ? w.readerTalkPassage : w.phoneVoiceReply,
      TalkPhase.listening => w.studyVoiceListening,
      TalkPhase.thinking => w.studyVoiceThinking,
      TalkPhase.answering =>
        talk.playing ? w.studyVoiceAnsweringAloud : w.studyVoiceAnswering,
      TalkPhase.timedOut =>
        talk.noAnswer ? w.studyVoiceNoAnswer : w.studyVoiceNothingHeard,
      TalkPhase.dropped => w.studyVoiceDropped,
      TalkPhase.paused => w.studyVoicePaused,
      TalkPhase.denied =>
        talk.microphoneDenied
            ? w.studyVoiceMicDenied
            : w.studyVoiceAccountDenied(talk.account),
      TalkPhase.ended => w.studyVoiceEnded,
    };
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final privacy = talk.simulated
        ? w.voiceSamplePrivacy
        : talk.microphoneDenied
        ? w.phoneVoiceClear
        : w.phoneVoicePrivacy;
    final output = talk.spoken
        ? (talk.simulated ? w.studyVoiceSpoken : w.studyVoiceDeviceSpeaker)
        : w.studyVoiceTextOnly;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final large = MediaQuery.textScalerOf(context).scale(17) > 23;
    final listening = talk.phase == TalkPhase.listening;
    final empty = talk.lines.isEmpty && talk.hearing.trim().isEmpty;
    final active = listening || talk.answering;
    return LayoutBuilder(
      builder: (context, box) {
        final compact = box.maxHeight < 494 || keyboard;
        final tight = box.maxHeight < 240;
        return Column(
          children: [
            if (tight)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Row(
                  children: [
                    Expanded(child: text(heading, 16, bold: true, lines: 1)),
                    circle(
                      w.studyVoiceEnd,
                      Icons.close_rounded,
                      finish,
                      flat: true,
                    ),
                  ],
                ),
              )
            else
              _Header(talk, heading, jacket, finish),
            Expanded(
              child: LayoutBuilder(
                builder: (context, body) => SingleChildScrollView(
                  reverse: !empty,
                  primary: false,
                  child: ConstrainedBox(
                    constraints: BoxConstraints(minHeight: body.maxHeight),
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(22, 16, 22, 18),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        mainAxisAlignment: empty
                            ? MainAxisAlignment.center
                            : MainAxisAlignment.end,
                        children: [
                          if (!empty) _VoiceLines(talk),
                          if (!compact && (empty || active)) TalkWave(active),
                          if (empty || talk.phase != TalkPhase.ready)
                            Semantics(
                              liveRegion: true,
                              child: text(
                                status(context),
                                empty && !compact ? 24 : 17,
                                weight: FontWeight.w600,
                                align: TextAlign.center,
                              ),
                            ),
                          if (empty) ...[
                            gap(10),
                            text(
                              talk.account,
                              15,
                              align: TextAlign.center,
                              color: muted,
                            ),
                            gap(4),
                            text(
                              output,
                              14,
                              align: TextAlign.center,
                              color: muted,
                            ),
                          ],
                          if (!compact && !large && empty) gap(32),
                          if (compact || large) ...[
                            gap(16),
                            text(
                              privacy,
                              14,
                              align: TextAlign.center,
                              color: muted,
                            ),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (listening)
              Semantics(
                liveRegion: true,
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    const Icon(Icons.circle, size: 10, color: Colors.redAccent),
                    gap(7),
                    Flexible(
                      child: text(
                        talk.simulated
                            ? w.voiceSampleListening
                            : w.studyVoiceMicOn,
                        15,
                        bold: true,
                      ),
                    ),
                  ],
                ),
              ),
            if (!empty && !compact)
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 20,
                  vertical: 10,
                ),
                child: text(
                  '${talk.account} · $output',
                  13,
                  color: muted,
                  align: TextAlign.center,
                ),
              ),
            Padding(
              padding: EdgeInsets.fromLTRB(18, 4, 18, tight ? 4 : 12),
              child: VoiceControls(talk, draft, send: send, singleLine: tight),
            ),
            if (!compact && !large)
              Padding(
                padding: const EdgeInsets.fromLTRB(32, 0, 32, 10),
                child: text(
                  privacy,
                  13,
                  color: muted,
                  height: 1.36,
                  align: TextAlign.center,
                ),
              ),
          ],
        );
      },
    );
  }
}

class _VoiceLines extends StatelessWidget {
  const _VoiceLines(this.talk);
  final Conversation talk;

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    Widget line(VoiceLine item) {
      final message = item.text.trim();
      final label = item.reader
          ? (item.stopped
                ? w.studyVoiceLineYouStopped(message)
                : w.studyVoiceLineYou(message))
          : (item.stopped
                ? w.studyVoiceLineAnswerStopped(message)
                : w.studyVoiceLineAnswer(message));
      return TweenAnimationBuilder<double>(
        tween: Tween(begin: 0, end: 1),
        duration: motion(context, 240),
        curve: Curves.easeOutCubic,
        builder: (c, value, child) => Transform.translate(
          offset: Offset(0, 10 * (1 - value)),
          child: child,
        ),
        child: Padding(
          padding: const EdgeInsets.only(bottom: 20),
          child: Semantics(
            label: label,
            excludeSemantics: true,
            child: Align(
              alignment: item.reader
                  ? AlignmentDirectional.centerEnd
                  : AlignmentDirectional.centerStart,
              child: Container(
                constraints: item.reader
                    ? const BoxConstraints(maxWidth: 288)
                    : null,
                padding: item.reader
                    ? const EdgeInsets.symmetric(horizontal: 15, vertical: 11)
                    : null,
                decoration: item.reader
                    ? pane(fill: tones.control, radius: 22)
                    : null,
                child: text(
                  item.stopped ? label : message,
                  item.reader ? 17 : 20,
                  height: 1.32,
                ),
              ),
            ),
          ),
        ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final item in talk.lines) line(item),
        if (talk.hearing.trim().isNotEmpty)
          line((reader: true, text: talk.hearing, stopped: false)),
      ],
    );
  }
}

class _Header extends StatelessWidget {
  const _Header(this.talk, this.heading, this.jacket, this.finish);
  final Conversation talk;
  final String heading;
  final Widget jacket;
  final VoidCallback finish;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      children: [
        Container(
          height: 5,
          width: 36,
          margin: const EdgeInsets.only(top: 8, bottom: 8),
          decoration: pane(fill: Tones.of(context).ink.withValues(alpha: .28)),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          child: Row(
            children: [
              jacket,
              gap(11),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(heading, 16, bold: true, lines: 2),
                    gap(2),
                    text(w.studyVoiceBookOnly, 14, color: muted, lines: 1),
                  ],
                ),
              ),
              gap(8),
              GlassSurface(
                child: circle(
                  talk.spoken ? w.studyVoiceTextOnly : w.studyVoiceSpoken,
                  talk.spoken
                      ? Icons.volume_up_outlined
                      : Icons.volume_off_outlined,
                  () => talk.choose(!talk.spoken),
                  flat: true,
                ),
              ),
              gap(10),
              GlassSurface(
                child: circle(
                  w.studyVoiceEnd,
                  Icons.close_rounded,
                  finish,
                  flat: true,
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
