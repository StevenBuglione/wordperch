import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'conversations.dart';
import 'voice.dart';

enum VoiceStage { listening, speaking, review }

class PreviewVoice extends StatefulWidget {
  const PreviewVoice(this.d, this.start, {super.key});
  final Display d;
  final VoiceStage start;
  @override
  State<PreviewVoice> createState() => _PreviewVoice();
}

class _PreviewVoice extends State<PreviewVoice> {
  late VoiceStage stage = widget.start;
  bool mutedMic = false;
  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final tv = d.couch;
    final nav = context.read<AppNavigation>();
    final s = nav.data;
    final type = s.scope.classify(question);
    void save() {
      final store = context.read<Conversations>();
      store.advance(type, s.scope, s.model, follow: false, fromRemote: tv);
      s.prompt = type.prompt;
      s.answer = store.latest!.answer;
      nav.back();
      nav.open(Scene.answer);
    }

    void end() => setState(() => stage = VoiceStage.review);
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(s.book, dim: .7),
        if (stage == VoiceStage.listening)
          VoiceSample(
            d,
            end,
            () => setState(() => stage = VoiceStage.speaking),
            prompt: mutedMic ? 'Muted' : type.prompt,
            muted: mutedMic,
          )
        else
          Center(
            child: SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(
                d.gutter,
                d.top + 62,
                d.gutter,
                d.bottom + 15,
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: tv ? 1170 : 640),
                child: Column(
                  children: [
                    text(
                      stage == VoiceStage.review
                          ? 'Keep this conversation?'
                          : 'Voice sample · Speaking',
                      tv ? 33 : 19,
                      color: gold,
                    ),
                    gap(18),
                    text(
                      type.prompt,
                      tv ? 42 : 24,
                      book: true,
                      align: TextAlign.center,
                    ),
                    gap(15),
                    text(
                      type.answer,
                      tv ? 54 : 28,
                      book: true,
                      height: 1.35,
                      align: TextAlign.center,
                    ),
                    gap(28),
                    Wrap(
                      alignment: WrapAlignment.center,
                      spacing: 12,
                      runSpacing: 12,
                      children: stage == VoiceStage.review
                          ? [
                              action(
                                'Keep conversation',
                                Icons.check,
                                save,
                                primary: true,
                                tv: tv,
                                first: tv,
                              ),
                              action('Discard', Icons.close, nav.back, tv: tv),
                            ]
                          : [
                              action(
                                'Interrupt',
                                Icons.stop,
                                () => setState(
                                  () => stage = VoiceStage.listening,
                                ),
                                tv: tv,
                                first: tv,
                              ),
                              action(
                                'Read passage',
                                Icons.menu_book,
                                () => nav.go(Destination.sceneSource),
                                tv: tv,
                              ),
                              action('End voice', Icons.close, end, tv: tv),
                            ],
                    ),
                  ],
                ),
              ),
            ),
          ),
        Positioned(
          left: d.gutter,
          right: d.gutter,
          top: d.top + 8,
          child: between([
            circle('Back', Icons.chevron_left, nav.back, size: tv ? 66 : 44),
            if (stage == VoiceStage.listening)
              circle(
                mutedMic ? 'Unmute' : 'Mute',
                mutedMic ? Icons.mic_off : Icons.mic,
                () => setState(() => mutedMic = !mutedMic),
                size: tv ? 66 : 44,
              ),
          ]),
        ),
      ],
    );
  }
}
