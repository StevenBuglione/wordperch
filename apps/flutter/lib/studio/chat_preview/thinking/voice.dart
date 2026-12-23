import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../reader/live/orb.dart';
import '../../../reader/live/talk.dart';
import '../../../reader/voice/live.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/look.dart';
import '../../../ui/wp_glyph.dart';
import 'line.dart';
import 'player.dart';
import 'trail.dart';

class ThinkingVoice extends StatefulWidget {
  const ThinkingVoice(
    this.talk,
    this.player, {
    required this.stage,
    required this.sheet,
    required super.key,
  });
  final LiveTalk talk;
  final TracePlayer player;
  final Element? Function() stage;
  final bool sheet;

  @override
  State<ThinkingVoice> createState() => ThinkingVoiceState();
}

class ThinkingVoiceState extends State<ThinkingVoice>
    with TickerProviderStateMixin {
  late final Ticker ticker = createTicker(_tick);
  Duration last = Duration.zero;
  Rect? asked;
  bool open = false, away = true;

  LiveTalk get talk => widget.talk;
  TracePlayer get player => widget.player;

  @override
  void initState() {
    super.initState();
    ticker.start().ignore();
  }

  @override
  void dispose() {
    ticker.dispose();
    super.dispose();
  }

  void _tick(Duration now) {
    final seconds = math.min((now - last).inMicroseconds / 1e6, .25);
    last = now;
    final thinking = talk.phase == LivePhase.thinking;
    if (thinking && !player.started) player.now = 0;
    player.advance(seconds);
    final gone = !thinking || !talk.expanded || player.trace.empty && !_waited;
    final at = gone ? asked : _question();
    if (at == asked && gone == away) return;
    setState(() {
      asked = at;
      away = gone;
      if (gone) open = false;
    });
  }

  bool get _waited => player.now > 400;

  Rect? _question() {
    final words = talk.stage.reader?.text ?? '';
    if (words.isEmpty) return null;
    final wide = talk.stage.opened ? 30.0 : 28.0;
    Rect? found;
    void visit(Element element) {
      if (element.widget case SettlingText(
        words: final said,
        :final style,
      ) when said == words && style.fontSize == wide) {
        final box = element.renderObject;
        if (box is RenderBox && box.hasSize) {
          found = box.localToGlobal(Offset.zero) & box.size;
        }
        return;
      }
      element.visitChildren(visit);
    }

    widget.stage()?.visitChildren(visit);
    return found;
  }

  void toggle() {
    setState(() => open = !open);
    if (!open || widget.sheet || talk.stage.opened) return;
    talk.stage
      ..opened = true
      ..look(null);
    talk.showCaptions(on: talk.captions);
  }

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.6,
    child: Builder(builder: _build),
  );

  Widget _build(BuildContext context) {
    final at = asked;
    if (at == null) return const SizedBox.shrink();
    final size = MediaQuery.sizeOf(context);
    final safe = MediaQuery.viewPaddingOf(context).bottom;
    final foot = safe + 12 + cornerOrb;
    final corner = talk.stage.opened;
    final beside = corner && at.bottom + 54 > size.height - foot;
    final body = !open || widget.sheet;
    return Material(
      type: MaterialType.transparency,
      child: IgnorePointer(
        ignoring: away,
        child: AnimatedOpacity(
          opacity: away ? 0 : 1,
          duration: motion(context, away ? 260 : 420),
          child: ListenableBuilder(
            listenable: player,
            builder: (context, _) => Stack(
              children: [
                Positioned(
                  left: StageLook.margin,
                  right: beside ? 92 : StageLook.margin,
                  top: at.bottom + (beside ? 2 : 8),
                  child: ThoughtLine(
                    player.trace,
                    open: open,
                    toggle: toggle,
                    size: 19,
                  ),
                ),
                if (!widget.sheet)
                  Positioned(
                    left: StageLook.margin,
                    right: StageLook.margin,
                    top:
                        at.bottom +
                        ThoughtLine.tallAt(context, 19) -
                        _Following.fade +
                        10,
                    bottom: foot + 14,
                    child: IgnorePointer(
                      ignoring: body,
                      child: AnimatedOpacity(
                        opacity: body ? 0 : 1,
                        duration: motion(context, body ? 180 : 460),
                        curve: const Interval(.3, 1, curve: Curves.easeOut),
                        child: ExcludeSemantics(
                          excluding: body,
                          child: _Following(
                            GestureDetector(
                              behavior: HitTestBehavior.opaque,
                              excludeFromSemantics: true,
                              onTap: toggle,
                              child: Trail(player.trace, size: 19),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                if (widget.sheet) _sheet(context, size),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _sheet(BuildContext context, Size size) => AnimatedPositioned(
    duration: motion(context, 420),
    curve: const Cubic(.32, .72, 0, 1),
    left: 0,
    right: 0,
    height: size.height * .5,
    bottom: open ? 0 : -size.height * .52,
    child: Material(
      color: Tones.of(context).raised,
      borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 14, 14, 0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                const SizedBox(width: 44),
                Expanded(
                  child: text(
                    'Thinking',
                    18,
                    bold: true,
                    align: TextAlign.center,
                  ),
                ),
                IconButton(
                  onPressed: toggle,
                  style: IconButton.styleFrom(
                    backgroundColor: Tones.of(context).control,
                    minimumSize: const Size.square(44),
                  ),
                  icon: const WpGlyph(Icons.close, size: 20),
                ),
              ],
            ),
            const SizedBox(height: 16),
            Expanded(child: _Following(Trail(player.trace))),
          ],
        ),
      ),
    ),
  );
}

class _Following extends StatelessWidget {
  const _Following(this.child);
  final Widget child;
  static const fade = 24.0;

  @override
  Widget build(BuildContext context) => ShaderMask(
    blendMode: BlendMode.dstIn,
    shaderCallback: (box) => LinearGradient(
      begin: Alignment.topCenter,
      end: Alignment.bottomCenter,
      stops: [0, fade / math.max(fade, box.height)],
      colors: const [Color(0x00000000), Color(0xff000000)],
    ).createShader(box),
    child: LayoutBuilder(builder: _list),
  );

  Widget _list(BuildContext context, BoxConstraints box) => ScrollConfiguration(
    behavior: ScrollConfiguration.of(context).copyWith(scrollbars: false),
    child: SingleChildScrollView(
      reverse: true,
      padding: const EdgeInsets.only(top: fade),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: math.max(0, box.maxHeight - fade),
        ),
        child: Align(alignment: Alignment.topCenter, child: child),
      ),
    ),
  );
}
