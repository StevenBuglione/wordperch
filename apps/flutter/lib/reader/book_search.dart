import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/reader_lookup.dart';
import '../domain/reader_citation.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

Future<void> findInBook(
  BuildContext context,
  ReadingSession reader,
  String id, {
  String initial = '',
}) async {
  reader.pause();
  final hit = await showPanel<BookHit>(
    context,
    _Search(reader.lookup(id), reader.section, reader.offset, initial),
  );
  if (hit != null && context.mounted) {
    await jumpTo(context, reader, hit.chapter, hit.offset);
  }
}

Future<void> jumpTo(
  BuildContext context,
  ReadingSession r,
  int chapter,
  int offset, {
  ReaderCitation? citation,
}) async {
  if (chapter < 0) {
    toast(context, context.words.clientThatPassageIsNoLongerInThis);
    return;
  }
  try {
    await r.load(chapter, offset);
    if (citation != null && context.mounted && !r.markCitation(citation)) {
      toast(context, context.words.tvReaderCitationChanged);
    }
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}

class _Search extends StatefulWidget {
  const _Search(this.lookup, this.chapter, this.offset, this.initial);
  final ReaderLookup lookup;
  final int chapter, offset;
  final String initial;
  @override
  State<_Search> createState() => _SearchState();
}

class _SearchState extends State<_Search> {
  late final query = TextEditingController(text: widget.initial);
  Timer? timer;
  StreamSubscription<BookHit>? request;
  final hits = <BookHit>[];
  bool busy = false;
  String? error;

  @override
  void initState() {
    super.initState();
    query.addListener(refresh);
    refresh();
  }

  String? previous;
  void refresh() {
    final term = query.text.trim();
    if (previous == term) return;
    previous = term;
    timer?.cancel();
    unawaited(request?.cancel());
    setState(() {
      hits.clear();
      error = null;
      busy = term.length >= 2;
    });
    if (!busy) return;
    timer = Timer(const Duration(milliseconds: 350), () {
      request = widget.lookup
          .search(term, widget.chapter, widget.offset)
          .listen(
            (hit) {
              if (mounted) setState(() => hits.add(hit));
            },
            onError: (Object e) {
              if (mounted) {
                setState(() {
                  error = humanError(e);
                  busy = false;
                });
              }
            },
            onDone: () {
              if (mounted) setState(() => busy = false);
            },
            cancelOnError: true,
          );
    });
  }

  @override
  void dispose() {
    timer?.cancel();
    unawaited(request?.cancel());
    query.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final room =
        MediaQuery.sizeOf(context).height -
        MediaQuery.viewInsetsOf(context).bottom;
    return SizedBox(
      height: math.max(180, room * .66),
      child: Column(
        children: [
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: query,
                  autofocus: widget.initial.isEmpty,
                  decoration: InputDecoration(
                    labelText: context.words.clientFindInBook,
                    prefixIcon: const WpGlyph(Icons.search),
                  ),
                  textInputAction: TextInputAction.search,
                  onSubmitted: (_) => FocusScope.of(context).unfocus(),
                ),
              ),
              circle(
                context.words.clientCloseSearch,
                Icons.close,
                () => Navigator.pop(context),
                flat: true,
              ),
            ],
          ),
          if (busy) const LinearProgressIndicator(),
          gap(12),
          Semantics(
            liveRegion: true,
            child: text(
              error ??
                  (hits.isEmpty
                      ? busy
                            ? 'Searching…'
                            : query.text.trim().length < 2
                            ? 'Search what you’ve read so far.'
                            : 'No matches in what you’ve read.'
                      : hits.length == 200
                      ? 'First 200 matches'
                      : '${hits.length} ${hits.length == 1 ? 'match' : 'matches'} so far'),
              15,
              color: muted,
            ),
          ),
          Expanded(
            child: ListView.builder(
              itemCount: hits.length,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              itemBuilder: (c, i) {
                final h = hits[i], t = h.text;
                return ListTile(
                  contentPadding: const EdgeInsets.symmetric(
                    vertical: 4,
                    horizontal: 8,
                  ),
                  title: text(
                    'Chapter ${h.chapter + 1}',
                    14,
                    bold: true,
                    color: muted,
                    phone: PhoneText.second,
                  ),
                  subtitle: Text.rich(
                    TextSpan(
                      text: t.before,
                      children: [
                        TextSpan(
                          text: t.match,
                          style: TextStyle(
                            color: Tones.paint(context, gold),
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        TextSpan(text: t.after),
                      ],
                    ),
                    style: type(
                      17,
                      book: true,
                      height: 1.42,
                      color: Tones.paint(context, white),
                    ),
                  ),
                  onTap: () => Navigator.pop(c, h),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
