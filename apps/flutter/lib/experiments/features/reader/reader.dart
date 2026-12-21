import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../bridge.dart' if (dart.library.js_interop) '../../bridge_web.dart';
import '../../catalog/jacket.dart';
import '../accounts/profile.dart';
import '../library/covers.dart';
import 'narration.dart';
import 'page_text.dart';
import 'reader_bar.dart';
import 'reading_controller.dart';
import 'remote.dart';
import 'word_stage.dart';

class Reader extends StatefulWidget {
  const Reader(this.d, this.visit, {super.key});
  final Display d;
  final Visit visit;
  @override
  State<Reader> createState() => _ReaderState();
}

class _ReaderState extends State<Reader> with WidgetsBindingObserver {
  late final nav = context.read<AppNavigation>();
  late final reader = ReadingController(
    nav.data,
    widget.visit.id,
    narrated: widget.visit.target != Destination.focus,
    rate: context.read<Narration>().rate,
  );
  final stage = FocusNode();
  bool playing = false;
  bool get focus => widget.visit.target == Destination.focus;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    if (widget.visit.playing) {
      reader.seek(20);
      reader.toggle();
      playing = true;
    }
    reader.addListener(_state);
    nav.addListener(_leave);
  }

  void _leave() {
    if (nav.current != widget.visit) {
      reader.pause();
    } else if (!focus) {
      reader.changeRate(context.read<Narration>().rate);
    }
  }

  void _state() {
    if (reader.active == playing) return;
    playing = reader.active;
    if (!focus || nav.current != widget.visit) return;
    if (playing || !widget.d.couch) stage.requestFocus();
    report(playing ? 'playing' : 'reader');
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) reader.pause();
  }

  @override
  void dispose() {
    nav.removeListener(_leave);
    reader.dispose();
    stage.dispose();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider.value(
    value: reader,
    child: Selector<ReadingController, bool>(
      selector: (_, r) => r.active,
      builder: (c, active, _) {
        final d = widget.d;
        final keys = focus && (active || !d.couch);
        return CallbackShortcuts(
          bindings: {
            if (widget.visit.target != Destination.page)
              const SingleActivator(LogicalKeyboardKey.space): reader.toggle,
            if (keys) ...{
              const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                  reader.sentence(1),
              const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                  reader.sentence(-1),
              const SingleActivator(LogicalKeyboardKey.arrowUp): () =>
                  reader.pace(reader.wpm + 25),
              const SingleActivator(LogicalKeyboardKey.arrowDown): () =>
                  reader.pace(reader.wpm - 25),
            },
            if (focus && active) ...{
              const SingleActivator(LogicalKeyboardKey.enter): reader.pause,
              const SingleActivator(LogicalKeyboardKey.select): reader.pause,
            },
          },
          child: Focus(
            focusNode: stage,
            autofocus: !d.couch || active,
            child: focus
                ? _FocusLayout(d, reader, active)
                : {
                    Destination.wrist,
                    Destination.drive,
                  }.contains(widget.visit.target)
                ? RemotePlayer(
                    d,
                    watch: widget.visit.target == Destination.wrist,
                  )
                : _ReadingLayout(d, widget.visit.target, reader),
          ),
        );
      },
    ),
  );
}

class _FocusLayout extends StatelessWidget {
  const _FocusLayout(this.d, this.r, this.active);
  final Display d;
  final ReadingController r;
  final bool active;
  @override
  Widget build(BuildContext context) {
    final bottom =
        d.bottom +
        (d.short
            ? 2
            : d.couch
            ? 20
            : 10);
    final edge =
        d.side +
        (d.mobile
            ? 16.0
            : d.couch
            ? 20.0
            : d.wide
            ? (d.w < 1200 ? 38.0 : 64.0)
            : d.split
            ? 44.0
            : 20.0);
    final spacing = d.short
        ? 3.0
        : d.h <= 640
        ? 8.0
        : d.couch
        ? 28.0
        : 16.0;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (!active) Light(r.id, dim: .57),
        WordStage(d, r, key: const ValueKey('word')),
        if (active)
          Positioned(
            left: edge,
            right: edge,
            bottom: d.bottom + spacing + 8,
            child: Center(
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: d.couch ? 1000 : 660),
                child: ChapterLine(d),
              ),
            ),
          )
        else ...[
          Positioned(
            left: edge,
            right: edge,
            top: d.top + (d.short ? 5 : 12),
            child: _ReaderHeader(d, true),
          ),
          FocusTransport(d, r),
          Positioned(
            left: edge,
            right: edge,
            bottom: bottom,
            child: Column(
              children: [
                PaceControl(d),
                if (!d.short) gap(spacing * .45),
                ReaderBar(d, Destination.focus),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

class _ReadingLayout extends StatelessWidget {
  const _ReadingLayout(this.d, this.mode, this.reader);
  final Display d;
  final Destination mode;
  final ReadingController reader;
  @override
  Widget build(BuildContext context) {
    final listen = mode == Destination.listen;
    final follow = mode != Destination.page;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (listen || !context.select<Profile, bool>((p) => p.on('Plain page')))
          Light(reader.id, dim: listen ? .24 : .79),
        Padding(
          padding: EdgeInsets.fromLTRB(
            d.gutter,
            d.top + (d.short ? 0 : 8),
            d.gutter,
            d.bottom + (d.short ? 4 : 12),
          ),
          child: Column(
            children: [
              _ReaderHeader(d, false),
              Expanded(
                child: Center(
                  child: listen ? _Cover(d, reader) : PageText(d, follow),
                ),
              ),
              if (follow) FollowTransport(d),
              if (!d.short) gap(14),
              ReaderBar(d, follow ? Destination.listen : Destination.page),
            ],
          ),
        ),
      ],
    );
  }
}

class _Cover extends StatelessWidget {
  const _Cover(this.d, this.r);
  final Display d;
  final ReadingController r;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final size = d.couch
        ? 292.0
        : d.short
        ? 40.0
        : d.h <= 640
        ? 125.0
        : d.wide
        ? 201.0
        : d.split
        ? 253.0
        : 170.0;
    return SingleChildScrollView(
      child: Column(
        children: [
          Jacket(r.id, size),
          if (d.h > 640) ...[
            gap(15),
            text(r.title, d.titleSize, book: true, align: TextAlign.center),
          ],
          action(
            'Read along',
            Icons.menu_book,
            () => nav.readerMode(Destination.along),
            flat: true,
            tint: gold,
            tv: d.couch,
          ),
        ],
      ),
    );
  }
}

class _ReaderHeader extends StatelessWidget {
  const _ReaderHeader(this.d, this.focus);
  final Display d;
  final bool focus;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final r = context.read<ReadingController>();
    final marked = context.select<ReadingController, bool>((r) => r.bookmarked);
    final size = d.couch ? 66.0 : 44.0;
    return Row(
      children: [
        circle(
          'Close reader',
          focus ? Icons.close : Icons.chevron_left,
          nav.back,
          size: size,
          surface: controlSurface(d.split),
        ),
        Expanded(
          child: focus
              ? const SizedBox.shrink()
              : Press(
                  'Chapters',
                  () => nav.go(Destination.queue),
                  SizedBox(
                    height: size,
                    child: Center(
                      child: DisclosureLabel(
                        r.id == 0
                            ? 'Ch. ${r.chapter + 1}  ·  ${r.heading}'
                            : r.title,
                        d.meta,
                      ),
                    ),
                  ),
                ),
        ),
        circle(
          'Bookmark',
          marked ? Icons.check : Icons.bookmark_border,
          r.bookmark,
          size: size,
          surface: controlSurface(d.split),
          tint: marked ? gold : white,
        ),
      ],
    );
  }
}
