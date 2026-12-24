import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/finished_book.dart';
import '../../../domain/notebook_visuals/note_source.dart';
import '../../cover_tint.dart';
import '../../press.dart';
import '../../tokens.dart';
import 'book_map_view.dart';
import 'copy.dart';
import 'look.dart';
import 'source_line.dart';

class FinishedBookBody extends StatefulWidget {
  const FinishedBookBody({
    required this.book,
    required this.tint,
    required this.copy,
    this.controller,
    this.open,
    this.openBook,
    this.cover,
    super.key,
  });
  final FinishedBook book;
  final CoverTint tint;
  final NotebookCopy copy;
  final BookMapController? controller;
  final ValueChanged<List<NoteSource>>? open;
  final ValueChanged<String>? openBook;
  final Widget Function(BuildContext context, String book)? cover;

  @override
  State<FinishedBookBody> createState() => _FinishedBookBodyState();
}

class _FinishedBookBodyState extends State<FinishedBookBody> {
  final opened = <FinishedPart>{};
  BookMapController? own;

  BookMapController get map =>
      widget.controller ?? (own ??= BookMapController());

  @override
  void dispose() {
    own?.dispose();
    super.dispose();
  }

  void _toggle(FinishedPart part) => setState(() {
    if (!opened.remove(part)) opened.add(part);
  });

  @override
  Widget build(BuildContext context) {
    final look = NotebookLook.of(context, widget.tint);
    final lines = finishedLines(widget.book, opened);
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: NotebookLook.margin),
      sliver: SliverList.builder(
        itemCount: lines.length + 1,
        findChildIndexCallback: (key) {
          final line = (key as ValueKey<FinishedLine?>).value;
          if (line == null) return 0;
          final at = lines.indexOf(line);
          return at < 0 ? null : at + 1;
        },
        itemBuilder: (context, i) => i == 0
            ? _Opening(
                widget.book,
                look,
                widget.copy,
                key: const ValueKey(null),
              )
            : KeyedSubtree(
                key: ValueKey<FinishedLine?>(lines[i - 1]),
                child: _line(lines[i - 1], look),
              ),
      ),
    );
  }

  Widget _line(FinishedLine line, NotebookLook look) {
    final book = widget.book, copy = widget.copy;
    return switch (line.row) {
      FinishedRow.heading => Padding(
        padding: const EdgeInsets.only(top: 30, bottom: 7),
        child: Semantics(
          header: true,
          child: Text(switch (line.part) {
            FinishedPart.wondered => copy.wondered,
            FinishedPart.changed => copy.changedMind,
            _ => copy.meetsAnother,
          }, style: look.section),
        ),
      ),
      FinishedRow.made => _Made(book.made[line.at], look, copy, widget.open),
      FinishedRow.map => _Keep(
        child: Padding(
          padding: const EdgeInsets.only(top: 2),
          child: BookMapView(
            map: book.map,
            tint: widget.tint,
            copy: copy,
            controller: map,
            open: widget.open,
          ),
        ),
      ),
      FinishedRow.wondered => _Question(
        book.wondered[line.at],
        look,
        copy,
        widget.open,
      ),
      FinishedRow.changed => _Turned(
        book.changed[line.at],
        look,
        copy,
        widget.open,
      ),
      FinishedRow.meets => _Meets(
        book.meets[line.at],
        look,
        copy,
        open: widget.open,
        openBook: widget.openBook,
        cover: widget.cover,
      ),
      FinishedRow.more => _More(
        opened.contains(line.part) ? copy.showFewer : copy.showAll(line.at),
        look,
        () => _toggle(line.part),
      ),
    };
  }
}

class _Keep extends StatefulWidget {
  const _Keep({required this.child});
  final Widget child;

  @override
  State<_Keep> createState() => _KeepState();
}

class _KeepState extends State<_Keep> with AutomaticKeepAliveClientMixin {
  @override
  bool get wantKeepAlive => true;

  @override
  Widget build(BuildContext context) {
    super.build(context);
    return widget.child;
  }
}

class _Opening extends StatelessWidget {
  const _Opening(this.book, this.look, this.copy, {super.key});
  final FinishedBook book;
  final NotebookLook look;
  final NotebookCopy copy;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Semantics(header: true, child: Text(copy.madeOfIt, style: look.title)),
      const SizedBox(height: 6),
      Text(
        book.sparse
            ? '${copy.keptNotes(book.notes)} ${copy.littleToGoOn}'
            : copy.keptNotes(book.notes),
        style: look.detail,
      ),
      const SizedBox(height: 12),
    ],
  );
}

class _Opens extends StatelessWidget {
  const _Opens(
    this.words,
    this.sources, {
    required this.copy,
    required this.open,
    required this.child,
    this.label,
  });
  final String words;
  final String? label;
  final List<NoteSource> sources;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (open == null || sources.isEmpty) {
      return MergeSemantics(child: child);
    }
    final from = label ?? NoteSourceLine.told(sources, copy);
    return Press(
      '$words ${copy.openSource(from)}',
      () => open!(sources),
      child,
      radius: UiCorner.cell,
      grow: false,
    );
  }
}

class _Made extends StatelessWidget {
  const _Made(this.statement, this.look, this.copy, this.open);
  final Statement statement;
  final NotebookLook look;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;

  @override
  Widget build(BuildContext context) => _Opens(
    statement.words,
    statement.sources,
    copy: copy,
    open: open,
    child: Padding(
      padding: const EdgeInsets.only(bottom: 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(statement.words, style: look.spoken(22)),
          if (statement.sources.isNotEmpty) ...[
            const SizedBox(height: 7),
            NoteSourceLine(
              NoteSourceLine.told(statement.sources, copy),
              look: look,
            ),
          ],
        ],
      ),
    ),
  );
}

class _Row extends StatelessWidget {
  const _Row(this.look, this.children);
  final NotebookLook look;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(vertical: 14),
    decoration: BoxDecoration(
      border: Border(top: BorderSide(color: look.hair)),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: children,
    ),
  );
}

class _Question extends StatelessWidget {
  const _Question(this.wondered, this.look, this.copy, this.open);
  final Wondered wondered;
  final NotebookLook look;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;

  @override
  Widget build(BuildContext context) {
    final answer = wondered.answer;
    final shown = answer == null || answer.sources.isEmpty
        ? wondered.question.sources
        : answer.sources;
    final label = NoteSourceLine.told(shown, copy);
    final told = answer?.words ?? copy.stillOpen;
    return _Opens(
      '${wondered.question.words} $told',
      {...wondered.question.sources, ...?answer?.sources}.toList(),
      label: label,
      copy: copy,
      open: open,
      child: _Row(look, [
        Text(wondered.question.words, style: look.spoken(20)),
        const SizedBox(height: 4),
        Text(told, style: look.detail),
        if (label.isNotEmpty) ...[
          const SizedBox(height: 5),
          NoteSourceLine(label, look: look),
        ],
      ]),
    );
  }
}

class _Turned extends StatelessWidget {
  const _Turned(this.changed, this.look, this.copy, this.open);
  final ChangedMind changed;
  final NotebookLook look;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;

  @override
  Widget build(BuildContext context) => _Row(look, [
    Text(changed.about, style: look.spoken(20)),
    const SizedBox(height: 9),
    _side(context, copy.before, changed.before, last: false),
    _side(context, copy.after, changed.after, last: true),
  ]);

  Widget _side(
    BuildContext context,
    String when,
    Statement said, {
    required bool last,
  }) => _Opens(
    '$when. ${said.words}',
    said.sources,
    copy: copy,
    open: open,
    child: _told(context, when, said, last: last),
  );

  Widget _told(
    BuildContext context,
    String when,
    Statement said, {
    required bool last,
  }) => CustomPaint(
    painter: _Thread(
      look,
      last: last,
      rtl: Directionality.of(context) == TextDirection.rtl,
      top: MediaQuery.textScalerOf(context).scale(14) * .66,
    ),
    child: Container(
      width: double.infinity,
      padding: EdgeInsetsDirectional.only(start: 24, bottom: last ? 0 : 16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(when, style: look.small),
          const SizedBox(height: 1),
          Text(
            said.words,
            style: look.detail.copyWith(color: last ? look.ink : null),
          ),
          if (said.sources.isNotEmpty) ...[
            const SizedBox(height: 4),
            NoteSourceLine(NoteSourceLine.told(said.sources, copy), look: look),
          ],
        ],
      ),
    ),
  );
}

class _Thread extends CustomPainter {
  const _Thread(
    this.look, {
    required this.last,
    required this.rtl,
    required this.top,
  });
  final NotebookLook look;
  final bool last, rtl;
  final double top;

  @override
  void paint(Canvas canvas, Size size) {
    final x = rtl ? size.width - 7.0 : 7.0;
    if (last) {
      canvas.drawCircle(Offset(x, top), 5, Paint()..color = look.hot);
      return;
    }
    canvas
      ..drawLine(
        Offset(x, top + 8),
        Offset(x, size.height + top - 9),
        Paint()
          ..strokeWidth = 2
          ..strokeCap = StrokeCap.round
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [look.second, look.hot],
          ).createShader(Rect.fromLTRB(x - 1, 0, x + 1, size.height)),
      )
      ..drawCircle(
        Offset(x, top),
        4,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = look.second,
      );
  }

  @override
  bool shouldRepaint(_Thread old) =>
      old.look != look || old.last != last || old.rtl != rtl || old.top != top;
}

class _Meets extends StatelessWidget {
  const _Meets(
    this.meeting,
    this.look,
    this.copy, {
    required this.open,
    required this.openBook,
    required this.cover,
  });
  final BookMeeting meeting;
  final NotebookLook look;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;
  final ValueChanged<String>? openBook;
  final Widget Function(BuildContext context, String book)? cover;

  @override
  Widget build(BuildContext context) {
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (openBook == null)
          Text(meeting.title, style: look.spoken(20))
        else
          Press(
            meeting.title,
            () => openBook!(meeting.book),
            Text(meeting.title, style: look.spoken(20)),
            radius: UiCorner.small,
            grow: false,
          ),
        _Opens(
          meeting.how.words,
          meeting.how.sources,
          copy: copy,
          open: open,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const SizedBox(height: 4),
              Text(meeting.how.words, style: look.detail),
              const SizedBox(height: 5),
              NoteSourceLine(
                NoteSourceLine.told(meeting.how.sources, copy),
                look: look,
              ),
            ],
          ),
        ),
      ],
    );
    return _Row(look, [
      if (cover == null)
        words
      else
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ExcludeSemantics(
              child: ClipRRect(
                borderRadius: BorderRadius.circular(6),
                child: SizedBox(
                  width: 46,
                  height: 69,
                  child: cover!(context, meeting.book),
                ),
              ),
            ),
            const SizedBox(width: 14),
            Expanded(child: words),
          ],
        ),
    ]);
  }
}

class _More extends StatelessWidget {
  const _More(this.label, this.look, this.run);
  final String label;
  final NotebookLook look;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      border: Border(top: BorderSide(color: look.hair)),
    ),
    child: Press(
      label,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 50),
        alignment: AlignmentDirectional.centerStart,
        child: Text(label, style: look.strong.copyWith(color: look.first)),
      ),
      radius: UiCorner.cell,
      grow: false,
    ),
  );
}
