import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/spoken_tail.dart';
import '../../../kit.dart';
import '../../../ui/cover_tint.dart';
import '../../../ui/notebook/visuals/spoken_line.dart' show WordsArrival;
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';
import '../../live/call_strip.dart';
import '../../live/orb.dart';
import '../../live/stage.dart';
import '../../live/talk.dart';
import '../../voice/live.dart';

typedef MissedNote = ({String label, bool up, VoidCallback go});

class PageTalk extends StatefulWidget {
  const PageTalk(
    this.live, {
    required this.tint,
    required this.tap,
    required this.keys,
    required this.safe,
    required this.typing,
    required this.tools,
    required this.chosen,
    this.hint = false,
    this.missed,
    super.key,
  });
  final LiveTalk live;
  final CoverTint tint;
  final VoidCallback tap;
  final double keys, safe;
  final bool typing, tools, chosen, hint;
  final MissedNote? missed;

  static const _lines = 5, _gap = 12.0, _status = 52.0;
  static double _low(BuildContext context) =>
      math.max<double>(MediaQuery.viewPaddingOf(context).bottom, 10) + 14;
  static double orbRoom(BuildContext context) => _low(context) + pageOrb + _gap;
  static double wordsRoom(BuildContext context) {
    final size = math.min(MediaQuery.textScalerOf(context).scale(17), 17 * 1.5);
    return math.max(
      orbRoom(context),
      _low(context) + _lines * size * 1.32 + 26 + _gap,
    );
  }

  @override
  State<PageTalk> createState() => PageTalkState();
}

typedef _Said = ({String text, bool reader});

class PageTalkState extends State<PageTalk> {
  final _heard = GlobalKey(), _row = GlobalKey();
  String? _landed;

  LiveTalk get live => widget.live;

  TextStyle _style(BuildContext context) => type(
    17,
    weight: FontWeight.w600,
    height: 1.32,
    tracking: -.3,
    color: Tones.of(context).ink,
  );

  _Said? get _said {
    final now = live.state;
    if (now == null || live.phase == LivePhase.connecting) return null;
    final reader = !live.answering;
    final text = spokenTail((reader ? now.reader : now.answer)?.text ?? '');
    if (text.isEmpty || reader && text == _landed) return null;
    return (text: text, reader: reader);
  }

  WordsArrival? lift() {
    final said = _said;
    final box = _heard.currentContext?.findRenderObject();
    final row = _row.currentContext?.findRenderObject();
    if (said == null || !said.reader || box is! RenderBox || !box.hasSize) {
      return null;
    }
    final style = _style(context);
    final line = MediaQuery.textScalerOf(
      context,
    ).clamp(maxScaleFactor: 1.5).scale(style.fontSize!);
    final status = math.max(PageTalk._status, line * style.height! + 26);
    final low = row is RenderBox && row.hasSize
        ? row.localToGlobal(Offset(0, row.size.height)).dy
        : null;
    return WordsArrival(
      said: said.text,
      from: box.localToGlobal(Offset.zero) & box.size,
      style: style,
      floor: low == null ? null : low - (pageOrb + status) / 2 - 8,
    );
  }

  void landed(WordsArrival words) => setState(() => _landed = words.said);

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: live,
    builder: (context, _) {
      final on = live.active;
      final typing = widget.typing;
      final keys = widget.keys;
      final low = keys > 0
          ? keys + 8
          : math.max<double>(widget.safe, 10) + (widget.tools ? 8 : 14);
      return AnimatedPositioned(
        duration: motion(context, 320),
        curve: curve,
        left: 16,
        right: 16,
        bottom: low + (widget.tools ? 66 : 0),
        child: Semantics(
          container: true,
          explicitChildNodes: true,
          sortKey: const OrdinalSortKey(4),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (!typing) _noticed(context, const EdgeInsets.only(bottom: 10)),
              Row(
                key: _row,
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  Expanded(
                    child: AnimatedSwitcher(
                      duration: motion(context, 240),
                      transitionBuilder: (child, shown) => FadeTransition(
                        opacity: shown,
                        child: ScaleTransition(
                          scale: Tween(begin: .94, end: 1.0).animate(shown),
                          alignment: Alignment.centerRight,
                          child: child,
                        ),
                      ),
                      child: typing
                          ? _noticed(context, EdgeInsets.zero)
                          : on && !live.expanded
                          ? _words(context)
                          : !on && widget.hint
                          ? _hint(context)
                          : const SizedBox(width: double.infinity),
                    ),
                  ),
                  gap(12),
                  _orb(context, on: on),
                ],
              ),
            ],
          ),
        ),
      );
    },
  );

  Widget _noticed(BuildContext context, EdgeInsets room) {
    final missed = widget.missed;
    return AnimatedSwitcher(
      key: const ValueKey('noticed'),
      duration: motion(context, 240),
      child: missed == null
          ? const SizedBox(width: double.infinity)
          : Padding(
              key: ValueKey(missed.label),
              padding: room,
              child: Center(
                heightFactor: 1,
                child: Semantics(
                  liveRegion: true,
                  child: TextFieldTapRegion(
                    child: GlassSurface(
                      radius: 22,
                      overArtwork: true,
                      child: Press(
                        missed.label,
                        missed.go,
                        _missedWords(context, missed),
                        grow: false,
                        radius: 22,
                      ),
                    ),
                  ),
                ),
              ),
            ),
    );
  }

  Widget _missedWords(BuildContext context, MissedNote missed) =>
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(14, 8, 18, 8),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8,
            children: [
              WpGlyph(
                missed.up ? Icons.arrow_upward : Icons.arrow_downward,
                size: 17,
                color: Tones.of(context).ink,
              ),
              Flexible(child: Text(missed.label, style: _style(context))),
            ],
          ),
        ),
      );

  Widget _hint(BuildContext context) => MediaQuery.withClampedTextScaling(
    key: const ValueKey('hint'),
    maxScaleFactor: 1.5,
    child: Align(
      alignment: Alignment.centerRight,
      child: GlassSurface(
        radius: 28,
        overArtwork: true,
        child: Press(
          context.words.pagesFirstHint,
          widget.tap,
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 13),
            child: Text(context.words.pagesFirstHint, style: _style(context)),
          ),
          grow: false,
          radius: 28,
        ),
      ),
    ),
  );

  Widget _orb(BuildContext context, {required bool on}) {
    final w = context.words;
    return TextFieldTapRegion(
      child: AnimatedScale(
        scale: widget.typing ? .66 : 1,
        alignment: Alignment.bottomRight,
        duration: motion(context, 320),
        curve: curve,
        child: Press(
          on ? '${liveStatus(w, live)}. ${w.composerExpand}' : w.pagesTalkHere,
          widget.tap,
          OrbHome(
            live,
            AnimatedOpacity(
              opacity: on && live.expanded ? 0 : 1,
              duration: motion(context, 200),
              child: LiveOrb(live.motion, tint: widget.tint, size: pageOrb),
            ),
          ),
          grow: false,
        ),
      ),
    );
  }

  Widget _words(BuildContext context) {
    final w = context.words;
    final said = _said;
    final status = liveStatus(w, live);
    final waiting = widget.chosen && !live.answering && live.problem == null;
    final text = waiting && said == null
        ? w.pagesJustThisLine
        : live.problem != null
        ? status
        : said?.text ?? status;
    return MediaQuery.withClampedTextScaling(
      key: const ValueKey('said'),
      maxScaleFactor: 1.5,
      child: Align(
        alignment: Alignment.centerRight,
        child: GlassSurface(
          radius: 28,
          overArtwork: true,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: Press(
                  '$text. ${w.composerExpand}',
                  live.expand,
                  Padding(
                    padding: const EdgeInsetsDirectional.fromSTEB(
                      18,
                      13,
                      2,
                      13,
                    ),
                    child: AnimatedSize(
                      duration: motion(context, 180),
                      curve: curve,
                      alignment: Alignment.topLeft,
                      child: TweenAnimationBuilder<double>(
                        key: ValueKey(_landed),
                        tween: Tween(begin: _landed == null ? 1 : 0, end: 1),
                        duration: motion(context, 340),
                        curve: const Interval(.5, 1),
                        builder: (_, shown, child) =>
                            Opacity(opacity: shown, child: child),
                        child: Text(
                          text,
                          key: _heard,
                          style: _style(context),
                          maxLines: PageTalk._lines,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ),
                  ),
                  grow: false,
                  radius: 28,
                ),
              ),
              EndCall(live),
            ],
          ),
        ),
      ),
    );
  }
}
