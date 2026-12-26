import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/quiet_question.dart';
import '../../ui/if_room.dart';
import '../../ui/motion.dart';
import '../../ui/press.dart';
import '../../ui/quiet_question.dart';
import '../../ui/tokens.dart';
import '../../ui/typography.dart';
import '../components.dart';
import '../display_options.dart';
import '../i18n/language.dart';
import '../page_taps.dart';
import 'chapter_ends.dart';
import 'desk.dart';

class QuietUnder extends StatefulWidget {
  const QuietUnder(
    this.desk,
    this.section, {
    required this.here,
    required this.go,
    super.key,
  });
  final QuietDesk desk;
  final int section;
  final bool here;
  final Future<void> Function(int section, int offset) go;

  @override
  State<QuietUnder> createState() => _QuietUnderState();
}

class _QuietUnderState extends State<QuietUnder> {
  bool _fits = false;
  QuietDesk get desk => widget.desk;

  ScrollPosition? _scroll;

  bool get _inView {
    final box = context.findRenderObject(),
        scroll = Scrollable.maybeOf(context);
    final view = scroll?.context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || view is! RenderBox) return true;
    final from = box.localToGlobal(Offset.zero, ancestor: view).dy;
    return from >= 0 && from + box.size.height <= view.size.height;
  }

  void _look() {
    if (!mounted) return;
    desk.seen(widget.section, on: widget.here && _fits && _inView);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scroll = Scrollable.maybeOf(context)?.position;
    if (scroll == _scroll) return;
    _scroll?.removeListener(_look);
    _scroll = scroll?..addListener(_look);
  }

  @override
  void didUpdateWidget(QuietUnder old) {
    super.didUpdateWidget(old);
    if (old.here != widget.here) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _look());
    }
  }

  @override
  void dispose() {
    _scroll?.removeListener(_look);
    if (widget.here) desk.seen(widget.section, on: false);
    super.dispose();
  }

  Future<void> _try(Future<bool> work) async {
    if (await work || !mounted) return;
    toast(context, context.words.quietNotKept);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: desk,
    builder: (context, _) {
      final line = desk.under(widget.section);
      if (line == null) return const SizedBox.shrink();
      final ink = PageTone.of(context, desk.r).palette(context).ink;
      return IfRoom(
        fits: (fits) {
          _fits = fits;
          _look();
        },
        child: TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: 1),
          duration: motion(context, 420),
          builder: (_, shown, child) => Opacity(opacity: shown, child: child),
          child: Padding(
            padding: const EdgeInsets.only(top: 30),
            child: OwnTap(switch (line) {
              _ when desk.stopped => _stopped(context, ink),
              final QuietAsk ask => _ask(context, ask, ink),
              final QuietBack back => _back(context, back, ink),
            }),
          ),
        ),
      );
    },
  );

  Widget _ask(BuildContext context, QuietAsk ask, Color ink) {
    final words = context.words;
    return QuietQuestion(
      ask.words,
      ask.choices,
      about: desk.r.endedBy(widget.section) == ask.chapter
          ? null
          : words.quietAbout(ask.chapter),
      chosen: desk.chosen,
      ink: ink,
      choose: (choice) => unawaited(_try(desk.choose(choice))),
      stopping: words.quietStop,
      stop: () => unawaited(_try(desk.stop(on: true))),
      after: words.quietComesBack,
    );
  }

  Widget _stopped(BuildContext context, Color ink) {
    final words = context.words;
    return Wrap(
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 16,
      children: [
        Semantics(
          liveRegion: true,
          child: QuietWords(words.quietStopped, ink, faint: true),
        ),
        Press(
          words.voiceUndo,
          () => unawaited(_try(desk.stop(on: false))),
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: UiSize.iconButton),
            child: Align(
              widthFactor: 1,
              heightFactor: 1,
              child: QuietWords(words.voiceUndo, ink),
            ),
          ),
          radius: 10,
        ),
      ],
    );
  }

  Widget _back(BuildContext context, QuietBack back, Color ink) {
    final line = back.line;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        QuietWords(
          '${context.words.quietThought(back.chapter, back.thought)} ${back.words}',
          ink,
        ),
        const SizedBox(height: 8),
        Press(
          line.words,
          () {
            final section = desk.r.edition.chapters.indexOf(line.href);
            if (section >= 0) unawaited(widget.go(section, line.start));
          },
          text(line.words, 19, book: true, color: ink, height: 1.4),
          radius: 10,
        ),
      ],
    );
  }
}
