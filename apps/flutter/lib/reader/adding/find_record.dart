import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/arrival.dart';
import '../../domain/record_search.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../front/authors_list.dart' show AuthorName;
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'desk.dart';
import 'pieces.dart';
import 'words.dart';

typedef Hit = ({String id, String name, String note, CoverRef? cover});

class HitRow extends StatelessWidget {
  const HitRow(this.session, this.hit, this.take, {super.key});
  final LibrarySession session;
  final Hit hit;
  final VoidCallback take;

  @override
  Widget build(BuildContext context) => Press(
    [hit.name, if (hit.note.isNotEmpty) hit.note].join(', '),
    take,
    Container(
      constraints: const BoxConstraints(minHeight: 52),
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Row(
        spacing: 14,
        children: [
          if (hit.cover case final cover?)
            SizedBox(
              width: 44,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: SeatedCover(session, cover, 60, widest: 44),
              ),
            ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                AuthorName(hit.name, PhoneText.body.size, lines: 2),
                if (hit.note.isNotEmpty)
                  text(
                    hit.note,
                    PhoneText.note.size,
                    color: quietOnTint(context),
                    lines: largeText(context) ? 3 : 2,
                  ),
              ],
            ),
          ),
        ],
      ),
    ),
    radius: 10,
    grow: false,
  );
}

class QuietLine extends StatelessWidget {
  const QuietLine(this.line, {super.key});
  final String line;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 8),
    child: Semantics(
      liveRegion: true,
      child: text(line, PhoneText.second.size, color: quietOnTint(context)),
    ),
  );
}

class FindRecord extends StatefulWidget {
  const FindRecord(
    this.desk,
    this.arrival,
    this.take, {
    this.atOnce = true,
    super.key,
  });
  final AddingDesk desk;
  final Arrival arrival;
  final void Function(RecordsFound among, BookChoice choice) take;
  final bool atOnce;

  @override
  State<FindRecord> createState() => _FindRecordState();
}

class _FindRecordState extends State<FindRecord> {
  late final title = TextEditingController(text: widget.arrival.subject);
  late final author = TextEditingController(
    text: widget.arrival.book?.authors.firstOrNull ?? '',
  );
  RecordsFound? found;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);
  bool busy = false;
  int request = 0;

  @override
  void initState() {
    super.initState();
    if (widget.atOnce) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) unawaited(_look());
      });
    }
  }

  @override
  void dispose() {
    title.dispose();
    author.dispose();
    super.dispose();
  }

  Future<void> _look() async {
    final current = ++request;
    final wanted = RecordSearch.of(title.text, author.text);
    if (wanted == null) {
      return setState(() {
        busy = false;
        found = null;
        problemSaid = title.text.trim().isEmpty
            ? null
            : (ReaderStrings w) => w.addingFindRecordIsbn;
      });
    }
    setState(() {
      busy = true;
      problemSaid = null;
    });
    RecordsFound? after;
    final wrong = await problemIn(
      context,
      () async =>
          after = await widget.desk.queue.search(widget.arrival.key, wanted),
    );
    if (!mounted || current != request) return;
    setState(() {
      busy = false;
      found = after;
      problemSaid = wrong;
    });
  }

  void _submit() {
    FocusScope.of(context).unfocus();
    unawaited(_look());
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, all = found;
    final whose = Field(
      author,
      hint: words.addingFindRecordAuthor,
      search: _submit,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Field(
          title,
          hint: words.addingFindRecordTitle,
          icon: Icons.search,
          search: _submit,
        ),
        gap(8),
        if (largeText(context)) ...[
          whose,
          gap(12),
          Pill(words.addingFindRecord, _submit),
        ] else
          Row(
            spacing: 8,
            children: [
              Expanded(child: whose),
              Pill(words.addingFindRecord, _submit),
            ],
          ),
        gap(10),
        if (busy)
          QuietLine(words.addingFindRecordBusy)
        else if (problem case final said?)
          QuietLine(said)
        else if (all != null) ...[
          if (all.choices.isEmpty && all.silent.isEmpty)
            QuietLine(words.addingFindRecordNone),
          for (final choice in all.choices)
            HitRow(
              widget.desk.session,
              _hit(words, choice, all.choices),
              () => widget.take(all, choice),
            ),
          if (all.silent.isNotEmpty)
            QuietLine(words.addingFindRecordSilent(all.silent.join(', '))),
        ],
      ],
    );
  }

  Hit _hit(ReaderStrings words, BookChoice choice, List<BookChoice> among) {
    final line = recordLine(words, choice, among, from: true);
    return (
      id: choice.id,
      name: line.name,
      note: line.note,
      cover: choice.cover == null
          ? null
          : choiceCover(choice, QuestionAbout.record),
    );
  }
}

Future<void> findRecord(
  BuildContext context,
  AddingDesk desk,
  String key, {
  bool atOnce = false,
}) => smallSheet<void>(context, _FindSheet(desk, key, atOnce));

class _FindSheet extends StatefulWidget {
  const _FindSheet(this.desk, this.key_, this.atOnce);
  final AddingDesk desk;
  final String key_;
  final bool atOnce;

  @override
  State<_FindSheet> createState() => _FindSheetState();
}

class _FindSheetState extends State<_FindSheet> {
  late final arrival = widget.desk.queue[widget.key_]!;
  bool busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  Future<void> _take(RecordsFound among, BookChoice choice) async {
    if (busy) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    final wrong = await problemIn(
      context,
      () => holdPage(
        context,
        () => widget.desk.queue.choose(widget.key_, among, choice),
      ),
    );
    if (!mounted) return;
    if (wrong == null) return leavePage(context);
    setState(() {
      busy = false;
      problemSaid = wrong;
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return IgnorePointer(
      ignoring: busy,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: text(
              words.addingAskRecord,
              PhoneText.heading.size,
              weight: FontWeight.w700,
              tracking: -.55,
            ),
          ),
          gap(4),
          text(
            words.addingFindRecordWhere,
            PhoneText.second.size,
            color: quiet(context),
            tracking: -.2,
          ),
          gap(16),
          if (problem case final said?) ...[SheetProblem(said), gap(10)],
          FindRecord(
            widget.desk,
            arrival,
            (among, choice) => unawaited(_take(among, choice)),
            atOnce: widget.atOnce,
          ),
        ],
      ),
    );
  }
}
