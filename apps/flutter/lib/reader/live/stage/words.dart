import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../domain/sentences.dart';
import '../../../domain/thinking.dart';
import '../../../kit.dart';
import '../../../ui/clear_top.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/look.dart';
import '../../thinking/aloud.dart';
import 'manner.dart';
import 'run.dart';

class SpokenWords extends StatefulWidget {
  const SpokenWords(
    this.run,
    this.look, {
    required this.over,
    required this.under,
    this.led = true,
    super.key,
  });
  final StageRun run;
  final StageLook look;
  final double over, under;
  final bool led;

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
    final now = '${widget.run.reader?.text}\n${widget.run.spoken}\n$room';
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
      final top =
          box.localToGlobal(Offset.zero, ancestor: whole).dy - widget.over;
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
    final reader = widget.run.reader;
    final lines = sentencesOf(widget.run.spoken);
    final speaking = widget.run.speaking;
    final thinking = widget.led ? widget.run.thinking : null;
    final open = widget.run.watching;
    return LayoutBuilder(
      builder: (context, box) {
        final room = box.maxHeight - widget.over - widget.under;
        _follow(room);
        return ScrollConfiguration(
          behavior: ScrollConfiguration.of(context).copyWith(scrollbars: false),
          child: ClearTop(
            clock: ClearTop.status(context),
            child: CustomScrollView(
              controller: scroll,
              physics: const BouncingScrollPhysics(),
              slivers: [
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(
                    StageLook.margin,
                    room * .2 + widget.over,
                    StageLook.margin,
                    0,
                  ),
                  sliver: SliverToBoxAdapter(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        if (reader != null && reader.text.isNotEmpty)
                          _Line(
                            key: lines.isEmpty
                                ? newest
                                : const ValueKey('asked'),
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
                            lit: widget.run.stopped
                                ? .42
                                : !speaking || i == lines.length - 1
                                ? 1
                                : .42,
                            child: Padding(
                              padding: EdgeInsets.only(top: i == 0 ? 30 : 20),
                              child: SettlingText(
                                line,
                                style: StageManner.spoken(context, look, 35),
                              ),
                            ),
                          ),
                        if (thinking != null)
                          Padding(
                            padding: const EdgeInsets.only(top: 8),
                            child: SpokenThinkingLine(
                              thinking,
                              open: open,
                              toggle: widget.run.watch,
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
                if (thinking != null && open)
                  _trail(context, thinking)
                else
                  SliverToBoxAdapter(
                    child: SizedBox(height: room * .5 + widget.under),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }

  Widget _trail(BuildContext context, Thinking thinking) => SliverLayoutBuilder(
    builder: (context, sliver) => SliverToBoxAdapter(
      child: SizedBox(
        height: math.max(
          sliver.viewportMainAxisExtent * .4,
          sliver.viewportMainAxisExtent - sliver.precedingScrollExtent,
        ),
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned(
              left: StageLook.margin,
              right: StageLook.margin,
              top: 2 - SpokenThinkingTrail.fade,
              bottom: widget.under + 2,
              child: SpokenThinkingTrail(
                thinking,
                close: widget.run.watch,
                chapter: widget.run.talk.desk.chapter,
              ),
            ),
          ],
        ),
      ),
    ),
  );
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
  const RunningCaption(this.run, this.look, {super.key});
  final StageRun run;
  final StageLook look;

  @override
  Widget build(BuildContext context) {
    final words = run.spoken;
    final lines = sentencesOf(words);
    return Padding(
      padding: const EdgeInsets.fromLTRB(StageLook.margin, 8, 92, 4),
      child: Semantics(
        label: words,
        excludeSemantics: true,
        child: Text(
          lines.isEmpty ? '' : lines.last,
          maxLines: 3,
          style: StageManner.spoken(context, look, 20),
        ),
      ),
    );
  }
}
