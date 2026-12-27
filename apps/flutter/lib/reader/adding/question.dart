import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/adding/queue.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../domain/arrival.dart';
import '../../domain/record_search.dart';
import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../front/authors_list.dart' show AuthorName;
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import 'desk.dart';
import 'find_record.dart';
import 'pieces.dart';
import 'words.dart';

class QuestionBody extends StatefulWidget {
  const QuestionBody(
    this.desk,
    this.arrival,
    this.question, {
    this.answered,
    this.inBook = false,
    super.key,
  });
  final AddingDesk desk;
  final Arrival arrival;
  final BookQuestion question;
  final VoidCallback? answered;
  final bool inBook;

  @override
  State<QuestionBody> createState() => _QuestionBodyState();
}

class _QuestionBodyState extends State<QuestionBody> {
  bool searching = false, busy = false;

  Future<void> _answer({BookChoice? choice, String? chosen}) => _send(
    (queue) => queue.answer(widget.arrival.key, choice: choice, chosen: chosen),
  );

  void _record(RecordsFound among, BookChoice choice) => unawaited(
    _send((queue) => queue.choose(widget.arrival.key, among, choice)),
  );

  Future<void> _send(Future<void> Function(AddingQueue queue) say) async {
    if (busy) return;
    final top = WayToTop.of(context);
    setState(() => busy = true);
    final done = await attempt(context, () => say(widget.desk.queue));
    if (done) top?.go();
    if (!mounted) return;
    setState(() => busy = false);
    if (done) widget.answered?.call();
  }

  void _none() {
    final closed =
        widget.question.about == QuestionAbout.record &&
        widget.arrival.closed != null;
    if (closed || widget.question.about == QuestionAbout.series) {
      return unawaited(_answer());
    }
    WayToTop.of(context)?.go();
    setState(() => searching = true);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, question = widget.question;
    final book = widget.arrival.book!;
    final head = searching
        ? wanted(words, widget.arrival, question)
        : asked(words, widget.arrival, question);
    return IgnorePointer(
      ignoring: busy,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _head(context, head),
          gap(20),
          if (searching && question.about == QuestionAbout.record)
            FindRecord(widget.desk, widget.arrival, _record)
          else if (searching)
            _Find(
              widget.desk,
              question.about,
              question.about == QuestionAbout.series
                  ? book.title
                  : widget.arrival.subject,
              {
                if (question.about == QuestionAbout.author)
                  widget.arrival.subject
                else
                  book.id,
                for (final choice in question.choices) choice.id,
              },
              (id) => unawaited(_answer(chosen: id)),
            )
          else
            _Choices(widget.desk, question, (choice) {
              unawaited(_answer(choice: choice));
            }),
          gap(18),
          PillRow([
            if (searching)
              Pill(words.addingLeaveIt, () => unawaited(_answer()))
            else
              Pill(noneOf(words, question), _none),
            if (!widget.inBook)
              Pill(
                words.addingReadNow,
                () => widget.desk.readBook(context, book),
              ),
          ]),
        ],
      ),
    );
  }

  Widget _head(BuildContext context, Asked head) {
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            head.ask,
            PhoneText.lead.size,
            weight: FontWeight.w700,
            tracking: -.5,
            height: 1.16,
          ),
        ),
        gap(4),
        text(
          head.clue,
          PhoneText.second.size,
          color: quietOnTint(context),
          tracking: -.2,
        ),
      ],
    );
    return widget.inBook
        ? words
        : BesideOrBelow(
            ArrivingCover(widget.desk.session, widget.arrival, 78),
            gap: 14,
            alignment: CrossAxisAlignment.start,
            child: words,
          );
  }
}

class _Choices extends StatelessWidget {
  const _Choices(this.desk, this.question, this.take);
  final AddingDesk desk;
  final BookQuestion question;
  final ValueChanged<BookChoice> take;

  @override
  Widget build(BuildContext context) {
    final all = question.choices;
    if (largeText(context)) {
      return Column(
        spacing: 14,
        children: [
          for (final choice in all)
            _Offer(desk, choice, question, () => take(choice), 96, true),
        ],
      );
    }
    return LayoutBuilder(
      builder: (context, box) {
        final across = all.length < 3 ? all.length : 3;
        final wide = (box.maxWidth - 14 * (across - 1)) / across;
        return Wrap(
          spacing: 13.99,
          runSpacing: 18,
          children: [
            for (final choice in all)
              SizedBox(
                width: wide,
                child: _Offer(
                  desk,
                  choice,
                  question,
                  () => take(choice),
                  wide.clamp(60.0, 92.0),
                  false,
                ),
              ),
          ],
        );
      },
    );
  }
}

class _Offer extends StatelessWidget {
  const _Offer(
    this.desk,
    this.choice,
    this.question,
    this.take,
    this.width,
    this.wide,
  );
  final AddingDesk desk;
  final BookChoice choice;
  final BookQuestion question;
  final VoidCallback take;
  final double width;
  final bool wide;

  QuestionAbout get about => question.about;

  bool get titled =>
      about == QuestionAbout.book || about == QuestionAbout.record;

  String _note(BuildContext context) {
    final number = question.twice(choice) && choice.books != null
        ? null
        : choice.number;
    if (about == QuestionAbout.series && number != null) {
      return context.words.addingAsBook(context.words.figures(volume(number)));
    }
    if (about == QuestionAbout.book || choice.books == null) {
      return choice.authors.join(', ');
    }
    return bookCount(context, choice.books!);
  }

  @override
  Widget build(BuildContext context) {
    final line = about == QuestionAbout.record
        ? recordLine(context.words, choice, question.choices)
        : (name: choice.name, note: _note(context));
    final note = line.note, high = width * 1.5;
    final lines = largeText(context) ? 3 : 2;
    final cover = SeatedCover(
      desk.session,
      choiceCover(choice, about),
      high,
      widest: width,
    );
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        about == QuestionAbout.author
            ? AuthorName(line.name, PhoneText.body.size, lines: 2)
            : text(
                line.name,
                titled ? PhoneText.second.size : PhoneText.body.size,
                weight: titled ? FontWeight.w500 : FontWeight.w600,
                tracking: -.2,
                height: 1.18,
                lines: 2,
              ),
        if (note.isNotEmpty) ...[
          gap(2),
          text(
            note,
            PhoneText.note.size,
            color: quietOnTint(context),
            lines: lines,
          ),
        ],
      ],
    );
    return Press(
      [line.name, if (note.isNotEmpty) note].join(', '),
      take,
      wide
          ? BesideOrBelow(cover, gap: 16, child: words)
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SizedBox(
                  height: high,
                  child: Align(
                    alignment: AlignmentDirectional.bottomStart,
                    child: cover,
                  ),
                ),
                gap(10),
                words,
              ],
            ),
      radius: 10,
      grow: false,
    );
  }
}

class _Find extends StatefulWidget {
  const _Find(this.desk, this.about, this.typed, this.known, this.take);
  final AddingDesk desk;
  final QuestionAbout about;
  final String typed;
  final Set<String> known;
  final ValueChanged<String> take;

  @override
  State<_Find> createState() => _FindState();
}

class _FindState extends State<_Find> {
  late final words = TextEditingController(text: widget.typed);
  List<Hit>? found;
  Object? problem;
  Timer? later;
  int request = 0;

  bool get authors => widget.about == QuestionAbout.author;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void dispose() {
    later?.cancel();
    words.dispose();
    super.dispose();
  }

  void _typed(String _) {
    later?.cancel();
    later = Timer(const Duration(milliseconds: 300), _look);
  }

  Future<void> _look() async {
    final current = ++request, asked = words.text.trim();
    if (asked.length < 2) return setState(() => found = null);
    try {
      final all = await widget.desk.session.browse.search(asked);
      if (!mounted || current != request) return;
      setState(() {
        found = _hits(all);
        problem = null;
      });
    } on Object catch (error) {
      if (!mounted || current != request) return;
      setState(() => problem = error);
    }
  }

  List<Hit> _hits(Matches all) =>
      (authors ? _writers(all) : _books(all)).take(6).toList();

  Iterable<Hit> _writers(Matches all) => [
    for (final one in all.groups)
      if (one.type == GroupType.author &&
          !widget.known.contains(one.id) &&
          !widget.known.contains(one.name))
        (
          id: one.id,
          name: one.name,
          note: bookCount(context, one.count ?? 0),
          cover:
              one.covers.firstOrNull ??
              CoverRef(id: one.id, title: one.name, drawn: true),
        ),
  ];

  Iterable<Hit> _books(Matches all) => [
    for (final book in {
      for (final book in [?all.top, ...all.books]) book.id: book,
    }.values)
      if (!widget.known.contains(book.id))
        (
          id: book.id,
          name: book.title,
          note: book.author ?? '',
          cover: CoverRef.of(book),
        ),
  ];

  @override
  Widget build(BuildContext context) {
    final strings = context.words, hits = found;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Field(
          words,
          hint: authors
              ? strings.addingFindAuthorHint
              : strings.addingFindBookHint,
          icon: Icons.search,
          changed: _typed,
        ),
        gap(6),
        if (problem case final error?)
          QuietLine(addingProblem(context, error))
        else if (hits != null && hits.isEmpty)
          QuietLine(strings.addingFindNothing),
        for (final hit in hits ?? const <Hit>[])
          HitRow(widget.desk.session, hit, () => widget.take(hit.id)),
      ],
    );
  }
}

Future<void> askSheet(
  BuildContext context,
  AddingDesk desk,
  List<Arrival> all,
) => showReaderSheet<void>(
  context: context,
  rounded: true,
  backgroundColor: Tones.of(context).raised,
  constraints: BoxConstraints(
    maxWidth: UiSize.sheet,
    maxHeight: MediaQuery.sizeOf(context).height * .88,
  ),
  builder: (_) => QuestionSheet(desk, all),
);

class QuestionSheet extends StatefulWidget {
  const QuestionSheet(this.desk, this.all, {super.key});
  final AddingDesk desk;
  final List<Arrival> all;

  @override
  State<QuestionSheet> createState() => _QuestionSheetState();
}

class _QuestionSheetState extends State<QuestionSheet> {
  int at = 0;
  late final desk = AddingDesk(
    widget.desk.session,
    widget.desk.queue,
    widget.desk.open,
    (book) {
      if (mounted) Navigator.pop(context);
      widget.desk.read(book);
    },
  );

  void _next() {
    if (at + 1 == widget.all.length) {
      Navigator.pop(context);
    } else {
      setState(() => at++);
    }
  }

  @override
  Widget build(BuildContext context) {
    final one = widget.all[at];
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const SheetGrip(),
        if (widget.all.length > 1) ...[
          gap(10),
          text(
            context.words.addingOf(at + 1, widget.all.length),
            PhoneText.note.size,
            color: quiet(context),
            weight: FontWeight.w500,
          ),
        ],
        Flexible(
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              24,
              16,
              24,
              24 +
                  MediaQuery.viewPaddingOf(context).bottom +
                  MediaQuery.viewInsetsOf(context).bottom,
            ),
            child: QuestionBody(
              desk,
              one,
              one.question!,
              answered: _next,
              key: ValueKey(one.key),
            ),
          ),
        ),
      ],
    );
  }
}
