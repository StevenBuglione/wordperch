import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'agents.dart';
import 'conversation.dart';
import 'deed_card.dart';
import 'phone_talk.dart';
import 'status.dart';
import 'wave.dart';

class TalkPanel extends StatefulWidget {
  const TalkPanel(
    this.conversation,
    this.heading, {
    this.jacket,
    this.options,
    super.key,
  });
  final VoidCallback? options;
  final Conversation conversation;
  final String heading;
  final Widget? jacket;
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
    talk.deeds?.onPlaying = finish;
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.hidden ||
        state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      talk.interrupt(background: true);
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    talk.deeds?.onPlaying = null;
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

  VoidCallback? get options => switch (widget.options) {
    null => null,
    final open => () {
      open();
      finish();
    },
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([talk, talk.deeds]),
    builder: (context, _) {
      if (widget.jacket case final cover?) {
        return PhoneTalk(
          talk,
          widget.heading,
          draft,
          finish: finish,
          send: send,
          jacket: cover,
          options: options,
        );
      }
      final listening = talk.phase == TalkPhase.listening;
      final short =
          MediaQuery.sizeOf(context).height < 500 ||
          MediaQuery.viewInsetsOf(context).bottom > 0;
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          text(
            context.words.readerTalkPassage,
            23,
            tracking: -.6,
            bold: true,
            align: TextAlign.center,
            phone: PhoneText.heading,
          ),
          text(
            widget.heading,
            15,
            color: muted,
            lines: 2,
            align: TextAlign.center,
          ),
          if (!short) TalkWave(listening || talk.phase == TalkPhase.answering),
          if (talk.microphoneOpen)
            Center(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 8,
                children: [
                  const WpGlyph(Icons.circle, color: Colors.redAccent, size: 9),
                  Flexible(
                    child: text(
                      talk.simulated
                          ? context.words.voiceSampleListening
                          : context.words.studyVoiceMicOn,
                      14,
                      bold: true,
                      phone: PhoneText.second,
                    ),
                  ),
                ],
              ),
            ),
          Semantics(
            liveRegion: true,
            child: text(
              talk.status(context.words),
              18,
              height: 1.35,
              align: TextAlign.center,
              phone: PhoneText.body,
            ),
          ),
          if (talk.hearing.trim().isNotEmpty || talk.lines.isNotEmpty)
            _Transcript(talk),
          if (talk.deeds case final deeds?) DeedCard(deeds),
          text(
            context.words.clientScopeThisBookOnly,
            13,
            color: muted,
            align: TextAlign.center,
          ),
          AgentLine(
            talk,
            talk.spoken
                ? context.words.clientAudioThisDeviceSSpeaker
                : context.words.clientAudioOffTextOnly,
            options: options,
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
                  talk.muted
                      ? context.words.voiceUnmute
                      : context.words.studyVoiceSpeak,
                  talk.muted ? Icons.mic_off_outlined : Icons.mic_outlined,
                  talk.speak,
                ),
              if (talk.canMute)
                _control(
                  context.words.studyVoiceMute,
                  Icons.mic_outlined,
                  talk.mute,
                ),
              if (listening && !talk.continuous)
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
          text(
            talk.simulated
                ? context.words.voiceSamplePrivacy
                : talk.continuous
                ? talk.privacy(context.words)
                : context.words.studyVoicePrivacy,
            13,
            color: muted,
            height: 1.35,
          ),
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
              color: danger ? const Color(0xffbc3138) : colors.ink,
            ),
            child: WpGlyph(
              icon,
              size: 26,
              color: danger ? Colors.white : colors.canvas,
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
    final w = context.words;
    String words(VoiceLine line) => line.stopped
        ? w.studyVoiceNowStopped(line.text.trim())
        : line.text.trim();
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
                      line.reader
                          ? w.studyVoiceLineYou(words(line))
                          : w.studyVoiceLineAnswer(words(line)),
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
          phone: PhoneText.lead,
        ),
      ],
    );
  }
}
