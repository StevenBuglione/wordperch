import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../../reader/corners/capsule.dart';
import '../../reader/corners/host.dart';
import '../../reader/corners/middle_proposal.dart';
import '../../reader/corners/room.dart';
import '../../reader/held_catch_up.dart';
import '../../reader/page_body.dart';
import '../../reader/reading_session.dart';
import '../../ui/catch_up/leaf.dart';
import '../../ui/catch_up/read_on.dart';
import '../../ui/catch_up/turned.dart';
import '../../ui/glass_menu.dart';
import '../../ui/motion.dart';
import '../../ui/story/look.dart';
import '../../ui/tones.dart';

class CatchUpOver extends StatefulWidget {
  const CatchUpOver({
    required this.page,
    required this.catchUp,
    required this.size,
    required this.stop,
    required this.look,
    this.talks = true,
    this.remember,
    this.elsewhere,
    this.made = true,
    super.key,
  });
  final Widget page;
  final CatchUp catchUp;
  final CatchUpSize size;
  final String stop;
  final StoryLook Function(Widget child) look;
  final bool talks, made;
  final VoidCallback? remember;
  final String? elsewhere;

  @override
  State<CatchUpOver> createState() => CatchUpOverState();
}

class CatchUpOverState extends State<CatchUpOver> {
  final _page = GlobalKey();
  final _leaf = GlobalKey<TurnedLeafState>();
  ReadingSession? _reader;
  int? _began;
  bool _line = true, _before = true, _asked = false;
  late bool _there = widget.size == CatchUpSize.leaf;

  CornersHost? _host() {
    CornersHost? found;
    void look(Element element) {
      if (element.widget case final CornersHost host) found = host;
      if (found == null) element.visitChildren(look);
    }

    _page.currentContext?.visitChildElements(look);
    return found;
  }

  void _follow() {
    final r = _reader;
    if (r == null || !mounted) return;
    final still = r.offset == _began;
    final stop = r.section == widget.catchUp.chapter - 1
        ? r.text.indexOf(widget.stop)
        : -1;
    setState(() {
      _line = _line && still;
      _before = _before && (stop < 0 || r.offset <= stop);
    });
  }

  @override
  void dispose() {
    _reader?.removeListener(_follow);
    super.dispose();
  }

  ({Widget? top, Widget? bottom}) _middles(ReadingSession r, bool leaf) => (
    top: leaf ? const SizedBox.shrink() : null,
    bottom: leaf
        ? ReadOnButton(const CatchUpWords().readOn, turn)
        : switch (widget.elsewhere) {
            final words? when _line => QuietCapsule(
              words,
              tap: () => setState(() => _line = false),
            ),
            _ => null,
          },
  );

  Future<void> _open(ReadingSession r, BookLine line) async {
    final section = line.chapter - 1;
    final (text, _) = await r.peek(section);
    final at = text.indexOf(line.words);
    turn();
    await r.load(section, at < 0 ? 0 : at);
  }

  HeldCatchUp get _held {
    const words = CatchUpWords();
    final story = widget.catchUp;
    return HeldCatchUp(
      !story.written
          ? words.aboutPlain(marked: story.marked.isNotEmpty)
          : widget.made && widget.size != CatchUpSize.nothing
          ? story.short
          : words.about(ideas: story.ideas),
      () => setState(() => _there = _asked = true),
    );
  }

  void _talk() {
    _host()?.acts.talk?.call();
    Timer(const Duration(milliseconds: 900), () {
      if (mounted) setState(() => _there = false);
    });
  }

  Future<void> _choose(BuildContext anchor) async {
    const words = CatchUpWords();
    final run = await showGlassMenu<VoidCallback>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      origin: AlignmentDirectional.bottomEnd,
      items: [
        GlassMenuItem(_talk, words.talk, Icons.graphic_eq),
        GlassMenuItem(
          () {
            widget.remember?.call();
            _talk();
          },
          words.tryFirst,
          Icons.record_voice_over_outlined,
        ),
      ],
    );
    run?.call();
  }

  void turn() => _leaf.currentState?.turn();

  @override
  Widget build(BuildContext context) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || _reader != null) return;
      final r = _host()?.r;
      if (r == null) return setState(() {});
      _reader = r..addListener(_follow);
      _began = r.offset;
      setState(() {});
    });
    final room = CornerRoom.of(context), r = _reader;
    final leaf = _there;
    final page = r == null || r.focus || r.listening;
    return Stack(
      fit: StackFit.expand,
      children: [
        MiddleProposal(
          (r) => _middles(r, leaf),
          catchUp: _held,
          child: KeyedSubtree(key: _page, child: widget.page),
        ),
        if (r != null &&
            widget.size != CatchUpSize.nothing &&
            !leaf &&
            !page &&
            _before)
          IgnorePointer(child: _StopMark(_page, widget.stop, r)),
        if (r != null && leaf)
          Positioned(
            left: 10,
            right: 10,
            top: room.close.bottom + 10,
            bottom: room.bottom + 2,
            child: Align(
              alignment: Alignment.topCenter,
              child: widget.look(
                TurnedLeaf(
                  key: _leaf,
                  arrives: _asked,
                  gone: () => setState(() => _there = false),
                  child: CatchUpLeaf(
                    widget.catchUp,
                    go: (line) => unawaited(_open(r, line)),
                    talk: widget.talks ? _talk : null,
                    held: widget.talks ? (at) => unawaited(_choose(at)) : null,
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _StopMark extends StatefulWidget {
  const _StopMark(this.page, this.stop, this.r);
  final GlobalKey page;
  final String stop;
  final ReadingSession r;

  @override
  State<_StopMark> createState() => _StopMarkState();
}

class _StopMarkState extends State<_StopMark> {
  Rect? _place;
  late final _pattern = RegExp(
    widget.stop
        .split('')
        .map((c) => c == ' ' ? r'\s+' : RegExp.escape(c))
        .join('\u00ad?'),
  );

  Rect? _find() {
    Rect? found;
    void look(Element element) {
      if (found != null) return;
      final box = element.renderObject;
      if (element is RenderObjectElement && box is RenderEditable) {
        final at = _pattern.firstMatch(box.text!.toPlainText());
        if (at != null) {
          final lines = box.getBoxesForSelection(
            TextSelection(baseOffset: at.start, extentOffset: at.end),
          );
          final home = context.findRenderObject()! as RenderBox;
          if (lines.isNotEmpty) {
            final line = lines.first.toRect();
            final spot =
                box.localToGlobal(line.topLeft, ancestor: home) & line.size;
            if ((Offset.zero & home.size).contains(spot.center)) found = spot;
          }
        }
      }
      element.visitChildren(look);
    }

    void body(Element element) {
      if (element.widget is PageBody) return look(element);
      element.visitChildren(body);
    }

    widget.page.currentContext?.visitChildElements(body);
    return found;
  }

  @override
  Widget build(BuildContext context) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final now = _find();
      if (now != _place) setState(() => _place = now);
    });
    final place = _place;
    if (place == null) return const SizedBox.expand();
    return Stack(
      children: [
        AnimatedPositioned(
          duration: motion(context, 160),
          left: 9,
          top: place.top + 3,
          width: 3,
          height: place.height - 6,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: gold,
              borderRadius: BorderRadius.circular(2),
            ),
          ),
        ),
      ],
    );
  }
}
