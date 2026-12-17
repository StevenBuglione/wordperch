import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../kit.dart';
import 'conversation.dart';
import 'status.dart';
import 'wave.dart';

class TalkPanel extends StatefulWidget {
  const TalkPanel(this.conversation, this.heading, {super.key});
  final Conversation conversation;
  final String heading;
  @override
  State<TalkPanel> createState() => _Panel();
}

class _Panel extends State<TalkPanel> with WidgetsBindingObserver {
  final draft = TextEditingController();
  Conversation get talk => widget.conversation;
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // A system permission dialog can make the app inactive while still visible.
    if (state == AppLifecycleState.hidden ||
        state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      talk.interrupt(background: true);
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    draft.dispose();
    super.dispose();
  }

  void send() {
    if (!talk.canType || draft.text.trim().isEmpty) return;
    talk.type(draft.text);
    draft.clear();
  }

  void finish() {
    talk.end();
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: talk,
    builder: (context, _) {
      final listening = talk.phase == TalkPhase.listening;
      final short =
          MediaQuery.sizeOf(context).height < 500 ||
          MediaQuery.viewInsetsOf(context).bottom > 0;
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          text(context.words.readerTalkPassage, 21, bold: true),
          text(widget.heading, 13, color: muted, lines: 1),
          if (!short) TalkWave(listening || talk.phase == TalkPhase.answering),
          Center(
            child: Container(
              decoration: pane(
                fill: listening
                    ? Colors.red.withValues(alpha: .16)
                    : Tones.of(context).control,
              ),
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 7),
              child: listening
                  ? Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        const Icon(
                          Icons.circle,
                          color: Colors.redAccent,
                          size: 9,
                        ),
                        gap(8),
                        Flexible(
                          child: text(
                            context.words.studyVoiceMicOn,
                            13,
                            bold: true,
                          ),
                        ),
                      ],
                    )
                  : ExcludeSemantics(
                      child: text(
                        '•  •  •',
                        12,
                        color:
                            talk.answering || talk.phase == TalkPhase.connecting
                            ? white
                            : muted,
                      ),
                    ),
            ),
          ),
          Semantics(
            liveRegion: true,
            child: text(
              talk.status,
              15,
              color: muted,
              height: 1.35,
              align: TextAlign.center,
            ),
          ),
          if (talk.hearing.trim().isNotEmpty || talk.lines.isNotEmpty)
            _Transcript(talk),
          Wrap(
            spacing: 16,
            runSpacing: 4,
            children: [
              text(context.words.clientScopeThisBookOnly, 13),
              text('Account: ${talk.account}', 13),
              text(
                talk.spoken
                    ? context.words.clientAudioThisDeviceSSpeaker
                    : context.words.clientAudioOffTextOnly,
                13,
              ),
            ],
          ),
          SegmentedButton<bool>(
            showSelectedIcon: false,
            segments: [
              ButtonSegment(
                value: true,
                label: Text(
                  context.words.studyVoiceSpoken,
                  textAlign: TextAlign.center,
                ),
              ),
              ButtonSegment(
                value: false,
                label: Text(context.words.studyVoiceTextOnly),
              ),
            ],
            selected: {talk.spoken},
            onSelectionChanged: (value) => talk.choose(value.single),
          ),
          Wrap(
            spacing: 24,
            alignment: WrapAlignment.center,
            children: [
              if (talk.canSpeak)
                _control(
                  context.words.studyVoiceSpeak,
                  Icons.mic_outlined,
                  talk.speak,
                ),
              if (listening)
                _control(
                  context.words.studyVoiceStopListening,
                  Icons.mic_off_outlined,
                  talk.interrupt,
                  caption: context.words.studyVoiceMute,
                ),
              if (talk.answering)
                _control(
                  context.words.settingsStop,
                  Icons.stop_rounded,
                  talk.interrupt,
                  caption: context.words.studyVoiceInterrupt,
                ),
              if (talk.phase == TalkPhase.dropped)
                _control(
                  context.words.studyVoiceReconnect,
                  Icons.refresh_rounded,
                  talk.resume,
                ),
              if (talk.phase == TalkPhase.paused)
                _control(
                  context.words.libraryContinue,
                  Icons.play_arrow_rounded,
                  talk.resume,
                ),
              _control(
                context.words.studyVoiceEnd,
                Icons.close,
                finish,
                caption: context.words.studyVoiceEndShort,
                danger: true,
              ),
            ],
          ),
          if (talk.canType)
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: draft,
                    textInputAction: TextInputAction.send,
                    onSubmitted: (_) => send(),
                    decoration: InputDecoration(
                      hintText: talk.lines.isEmpty
                          ? context.words.studyVoiceTypeQuestion
                          : context.words.studyVoiceTypeFollowUp,
                    ),
                  ),
                ),
                gap(8),
                ValueListenableBuilder(
                  valueListenable: draft,
                  builder: (_, value, _) => TextButton(
                    onPressed: value.text.trim().isEmpty ? null : send,
                    child: Text(context.words.settingsSend),
                  ),
                ),
              ],
            ),
          text(context.words.studyVoicePrivacy, 13, color: muted, height: 1.35),
        ],
      );
    },
  );
  Widget _control(
    String label,
    IconData icon,
    VoidCallback tap, {
    String? caption,
    bool danger = false,
  }) {
    final colors = Tones.of(context);
    return Press(
      label,
      tap,
      Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 56,
            height: 56,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: danger ? const Color(0xffbc3138) : colors.control,
            ),
            child: WpGlyph(
              icon,
              size: 26,
              color: danger ? Colors.white : colors.ink,
            ),
          ),
          gap(5),
          text(caption ?? label, 13),
        ],
      ),
      key: ValueKey(label),
      first: !danger,
    );
  }
}

class _Transcript extends StatelessWidget {
  const _Transcript(this.talk);
  final Conversation talk;
  @override
  Widget build(BuildContext context) {
    final lines = talk.lines;
    final hasPartial = talk.hearing.trim().isNotEmpty;
    final current = hasPartial
        ? (reader: true, text: talk.hearing, stopped: false)
        : lines.last;
    String words(VoiceLine line) =>
        line.text.trim() + (line.stopped ? ' (stopped)' : '');
    final earlier = hasPartial ? lines : lines.take(lines.length - 1);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [
        if (earlier.isNotEmpty)
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 110),
            child: SingleChildScrollView(
              reverse: true,
              primary: false,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 6,
                children: [
                  for (final line in earlier)
                    text(
                      '${line.reader ? "You" : "Answer"}: ${words(line)}',
                      13,
                      height: 1.4,
                      color: muted,
                    ),
                ],
              ),
            ),
          ),
        text(
          current.reader ? '“${words(current)}”' : words(current),
          21,
          height: 1.3,
          lines: 6,
        ),
      ],
    );
  }
}
