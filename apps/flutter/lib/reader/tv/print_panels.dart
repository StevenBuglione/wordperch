import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../place_store.dart';
import '../print_controller.dart';
import '../reading_session.dart';
import 'panel.dart';

Future<void> showTvPrintDisplay(BuildContext context, ReadingSession r) =>
    showTvPanel<void>(context, (_) => _Display(r));

class _Display extends StatelessWidget {
  const _Display(this.r);
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r,
    builder: (context, _) {
      final w = context.words, layout = r.print!;
      final two = r.look.comicLayout(true) == 'two';
      final rtl = r.look.rightToLeft(layout.rtl);
      void turn() => r.appearance((s) => s.setDirection(!rtl));
      void pages() =>
          r.appearance((s) => s.setComicLayout(two ? 'single' : 'two'));
      final series = layout.series?.trim() ?? '';
      return TvPanel(
        w.readerComicDisplay,
        ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
          children: [
            TvLine(
              w.readerComicLayout,
              first: true,
              value: two ? w.readerComicTwo : w.readerComicSingle,
              less: pages,
              more: pages,
              run: null,
            ),
            if (layout.comic)
              TvLine(
                w.readerComicDirection,
                value: rtl ? w.readerComicRtl : w.readerComicLtr,
                less: turn,
                more: turn,
                run: null,
              ),
            Padding(
              padding: const EdgeInsets.fromLTRB(48, 20, 48, 12),
              child: text(
                series.isEmpty
                    ? w.readerComicKeptBookDevice
                    : w.readerComicKeptSeriesDevice(series),
                25,
                height: 1.4,
                color: Tones.of(context).secondary,
              ),
            ),
          ],
        ),
      );
    },
  );
}

Future<int?> showTvPrintPages(
  BuildContext context,
  PrintController controller,
  Places places,
) => showTvPanel<int>(context, (_) => _Pages(controller, places));

class _Pages extends StatefulWidget {
  const _Pages(this.controller, this.places);
  final PrintController controller;
  final Places places;

  @override
  State<_Pages> createState() => _PagesState();
}

class _PagesState extends State<_Pages> {
  static const _across = 4, _edge = 48.0, _space = 24.0;
  static const _width =
      (tvPanelWidth - 2 * _edge - (_across - 1) * _space) / _across;
  static const _height = _width * 1.45, _name = 52.0;

  late final _scroll = ScrollController(
    initialScrollOffset:
        ((widget.controller.page ~/ _across - 1) * (_height + _name + _space))
            .clamp(0, double.infinity),
  );

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.controller, layout = p.layout;
    return TvPanel(
      context.words.pagesFoundPages,
      ListenableBuilder(
        listenable: widget.places,
        builder: (context, _) {
          final marked = {
            for (final mark in widget.places.items)
              layout.pageOf(mark.href, mark.offset),
          };
          return Directionality(
            textDirection: p.reader.look.rightToLeft(layout.rtl) && layout.comic
                ? TextDirection.rtl
                : TextDirection.ltr,
            child: GridView.builder(
              shrinkWrap: true,
              controller: _scroll,
              padding: const EdgeInsets.fromLTRB(_edge, 16, _edge, 40),
              gridDelegate: const SliverGridDelegateWithFixedCrossAxisCount(
                crossAxisCount: _across,
                mainAxisExtent: _height + _name,
                mainAxisSpacing: _space,
                crossAxisSpacing: _space,
              ),
              itemCount: layout.pages.length,
              itemBuilder: (context, index) => _Small(
                p.reader,
                index,
                here: index == p.page,
                marked: marked.contains(index),
                key: ValueKey(index),
              ),
            ),
          );
        },
      ),
    );
  }
}

class _Small extends StatefulWidget {
  const _Small(
    this.r,
    this.index, {
    required this.here,
    required this.marked,
    super.key,
  });
  final ReadingSession r;
  final int index;
  final bool here, marked;

  @override
  State<_Small> createState() => _SmallState();
}

class _SmallState extends State<_Small> {
  static const _settles = Duration(milliseconds: 180);
  Uint8List? _bytes;
  Timer? _asks;

  @override
  void initState() {
    super.initState();
    _asks = Timer(_settles, () => unawaited(_look()));
  }

  @override
  void dispose() {
    _asks?.cancel();
    super.dispose();
  }

  Future<void> _look() async {
    try {
      final width = widget.r.print!.widths.first;
      final bytes = await widget.r.images.image(widget.index, width);
      if (mounted) setState(() => _bytes = bytes);
    } on Object catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final total = widget.r.print!.pages.length;
    return Semantics(
      selected: widget.here ? true : null,
      child: Press(
        [
          words.readerOriginalPageOf(widget.index + 1, total),
          if (widget.marked) words.readerBookmarks,
        ].join(', '),
        () => Navigator.pop(context, widget.index),
        Builder(builder: _face),
        first: widget.here,
        radius: 18,
        grow: false,
      ),
    );
  }

  Widget _face(BuildContext context) {
    final tones = Tones.of(context), bytes = _bytes;
    final focused = Standing.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 8, 8, 0),
      child: Column(
        children: [
          Expanded(
            child: Center(
              child: AspectRatio(
                aspectRatio: widget.r.print!.pages[widget.index].ratio,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(10),
                  child: ColoredBox(
                    color: tones.ink.withValues(alpha: .12),
                    child: bytes == null
                        ? null
                        : Image.memory(
                            bytes,
                            cacheWidth: 240,
                            fit: BoxFit.cover,
                            excludeFromSemantics: true,
                            errorBuilder: (_, _, _) => const SizedBox.shrink(),
                          ),
                  ),
                ),
              ),
            ),
          ),
          SizedBox(
            height: 44,
            child: MediaQuery.withNoTextScaling(
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: 8,
                children: [
                  if (widget.marked)
                    WpGlyph(Icons.bookmark, size: 22, color: tones.ink),
                  text(
                    '${widget.index + 1}',
                    25,
                    weight: widget.here ? FontWeight.w700 : FontWeight.w500,
                    color: focused || widget.here ? tones.ink : tones.secondary,
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
