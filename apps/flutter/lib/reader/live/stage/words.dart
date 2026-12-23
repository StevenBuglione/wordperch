import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../domain/sentences.dart';
import '../../../kit.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/look.dart';
import '../session.dart';

class SpokenWords extends StatefulWidget {
  const SpokenWords(this.live, this.look, {super.key});
  final LiveSession live;
  final StageLook look;

  @override
  State<SpokenWords> createState() => _SpokenWordsState();
}

class _SpokenWordsState extends State<SpokenWords> {
  final scroll = ScrollController();
  final newest = GlobalKey();
  String shown = '';

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void _follow(double room) {
    final now =
        '${widget.live.reader?.text}\n${widget.live.answer?.text}\n$room';
    if (now == shown) return;
    shown = now;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final box = newest.currentContext?.findRenderObject();
      final whole = context.findRenderObject();
      if (!mounted ||
          !scroll.hasClients ||
          box is! RenderBox ||
          whole is! RenderBox) {
        return;
      }
      final top = box.localToGlobal(Offset.zero, ancestor: whole).dy;
      final foot = top + box.size.height;
      final by = foot - room * .74 > 0
          ? foot - room * .74
          : top < room * .2 && scroll.offset > 0
          ? top - room * .3
          : 0.0;
      if (by.abs() < 2) return;
      final to = (scroll.offset + by).clamp(
        0.0,
        scroll.position.maxScrollExtent,
      );
      if (MediaQuery.disableAnimationsOf(context)) {
        scroll.jumpTo(to);
      } else {
        unawaited(
          scroll.animateTo(
            to,
            duration: StageLook.moving,
            curve: StageLook.settle,
          ),
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final look = widget.look;
    final reader = widget.live.reader, answer = widget.live.answer;
    final lines = sentencesOf(answer?.text ?? '');
    final speaking = widget.live.phase == LivePhase.speaking;
    return LayoutBuilder(
      builder: (context, box) {
        _follow(box.maxHeight);
        return ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              Color(0x00000000),
              Color(0xff000000),
              Color(0xff000000),
              Color(0x00000000),
            ],
            stops: [0, .09, .88, 1],
          ).createShader,
          child: SingleChildScrollView(
            controller: scroll,
            physics: const BouncingScrollPhysics(),
            padding: EdgeInsets.fromLTRB(
              StageLook.margin,
              box.maxHeight * .2,
              StageLook.margin,
              box.maxHeight * .5,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (reader != null && reader.text.isNotEmpty)
                  _Line(
                    key: lines.isEmpty ? newest : const ValueKey('asked'),
                    lit: lines.isEmpty ? 1 : .42,
                    child: SettlingText(
                      reader.text,
                      style: look.title().copyWith(
                        fontSize: 30,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                for (final (i, line) in lines.indexed)
                  _Line(
                    key: i == lines.length - 1 ? newest : ValueKey(i),
                    lit: answer?.stopped ?? false
                        ? .42
                        : !speaking || i == lines.length - 1
                        ? 1
                        : .42,
                    child: Padding(
                      padding: EdgeInsets.only(top: i == 0 ? 30 : 20),
                      child: SettlingText(line, style: look.spoken(35)),
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _Line extends StatelessWidget {
  const _Line({required this.lit, required this.child, super.key});
  final double lit;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedOpacity(
    opacity: lit,
    duration: motion(context, 520),
    curve: Curves.easeOut,
    child: child,
  );
}

class RunningCaption extends StatelessWidget {
  const RunningCaption(this.live, this.look, {super.key});
  final LiveSession live;
  final StageLook look;

  @override
  Widget build(BuildContext context) {
    final words = live.answer?.text ?? '';
    final lines = sentencesOf(words);
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        StageLook.margin,
        8,
        StageLook.margin,
        4,
      ),
      child: Semantics(
        label: words,
        excludeSemantics: true,
        child: Text(
          lines.isEmpty ? '' : lines.last,
          maxLines: 3,
          style: look.spoken(20),
        ),
      ),
    );
  }
}
