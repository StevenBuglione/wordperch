import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';

import 'agents.dart';
import 'conversation.dart';
import 'deed_card.dart';
import 'status.dart';
import 'voice_controls.dart';
import 'wave.dart';

Future<void> showPhoneTalk(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  Widget content,
) => showReaderSheet<void>(
  context: context,
  constraints: readingSheetConstraints(context),
  barrierColor: Colors.black54,

  rounded: true,
  builder: (c) => FractionallySizedBox(
    heightFactor: displayOf(c).portraitTablet
        ? .79
        : displayOf(c).sidePanels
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
    this.options,
    super.key,
  });
  final VoidCallback? options;
  final Conversation talk;
  final String heading;
  final TextEditingController draft;
  final VoidCallback finish, send;
  final Widget jacket;

  String status(BuildContext context) {
    final w = context.words;
    return switch (talk.phase) {
      TalkPhase.connecting => w.studyVoiceConnecting(talk.account),
      TalkPhase.ready when talk.muted => talk.status(w),
      TalkPhase.ready =>
        talk.lines.isEmpty ? w.readerTalkPassage : w.phoneVoiceReply,
      _ => talk.progress(w),
    };
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final privacy = talk.simulated ? w.voiceSamplePrivacy : talk.privacy(w);
    final output = talk.spoken
        ? (talk.simulated ? w.studyVoiceSpoken : w.studyVoiceDeviceSpeaker)
        : w.studyVoiceTextOnly;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final large = MediaQuery.textScalerOf(context).scale(17) > 23;
    final listening = talk.phase == TalkPhase.listening;
    final empty = talk.lines.isEmpty && talk.hearing.trim().isEmpty;
    final active = listening || talk.answering;
    final asking = large && (talk.deeds?.latest != null);
    return LayoutBuilder(
      builder: (context, box) {
        final compact = box.maxHeight < 494 || keyboard;
        final tight = box.maxHeight < 240;
        final live = talk.continuous && !tight && (active || talk.muted);
        final pinnedPrivacy = !compact && !large;
        return Column(
          children: [
            if (tight)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Row(
                  children: [
                    Expanded(
                      child: text(
                        heading,
                        16,
                        bold: true,
                        lines: 1,
                        phone: PhoneText.body,
                      ),
                    ),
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
                          if (!live && (empty || talk.phase != TalkPhase.ready))
                            Semantics(
                              liveRegion: true,
                              child: text(
                                status(context),
                                empty && !compact ? 22 : 17,
                                weight: FontWeight.w600,
                                align: TextAlign.center,
                              ),
                            ),
                          if (empty) ...[
                            gap(10),
                            AgentLine(talk, output, options: options),
                          ],
                          if (!compact && !large && empty) gap(32),
                          if (!pinnedPrivacy) ...[
                            gap(16),
                            text(
                              privacy,
                              14,
                              align: TextAlign.center,
                              color: muted,
                              phone: PhoneText.second,
                            ),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (listening && !talk.continuous) VoiceIndicator(talk),
            if (!compact && !asking && !empty)
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 20,
                  vertical: 10,
                ),
                child: AgentLine(talk, output, options: options),
              ),
            if (talk.deeds case final deeds?)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 18),
                child: DeedCard(
                  deeds,
                  tallest: tight ? box.maxHeight * .4 : box.maxHeight * .5,
                ),
              ),
            Padding(
              padding: EdgeInsets.fromLTRB(18, 4, 18, tight ? 4 : 12),
              child: VoiceControls(
                talk,
                draft,
                send: send,
                singleLine: tight,
                activity: live ? VoiceIndicator(talk) : null,
              ),
            ),
            if (pinnedPrivacy && !asking)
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
                    text(
                      heading,
                      16,
                      bold: true,
                      lines: 2,
                      phone: PhoneText.body,
                    ),
                    gap(2),
                    text(
                      w.studyVoiceBookOnly,
                      14,
                      color: muted,
                      lines: 1,
                      phone: PhoneText.note,
                    ),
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
