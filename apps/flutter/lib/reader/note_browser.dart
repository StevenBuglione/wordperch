import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/hint_ink.dart';
import '../ui/menu_look.dart';
import '../ui/whole_label.dart';
import '../ui/worded_end.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'note_list.dart';
import 'notebook_index.dart';
import 'notes/hold.dart';
import 'page_top.dart';

class NoteSearch extends StatelessWidget {
  const NoteSearch(this.index, this.search, this.find, {super.key});
  final NotebookIndex index;
  final TextEditingController search;
  final FocusNode find;
  @override
  Widget build(BuildContext context) {
    final w = context.words,
        tv = displayOf(context).couch,
        ink = Tones.of(context).ink;
    final phone = displayOf(context).mobile;
    final hint = phone ? w.clientSearchNotes : w.notesSearch;
    final faint = type(
      tv ? 24 : 15,
      color: phone ? hintInk(context) : ink.withValues(alpha: .65),
    );
    final (plain, whole) = WholeLabel.of(context, hint, faint);
    void clear() {
      search.clear();
      index.query('');
    }

    final field = Row(
      spacing: 6,
      children: [
        Expanded(
          child: Semantics(
            container: true,
            label: search.text.isEmpty ? null : hint,
            child: TextField(
              controller: search,
              focusNode: find,
              onChanged: index.query,
              style: type(tv ? 24 : 15, color: ink),
              autocorrect: false,
              textInputAction: TextInputAction.done,
              decoration: InputDecoration(
                hintText: plain,
                hint: whole,
                suffixIcon: phone && search.text.isNotEmpty
                    ? Press(
                        w.notesClearSearch,
                        clear,
                        const SizedBox.square(
                          dimension: 44,
                          child: Center(
                            child: WpGlyph(Icons.cancel_rounded, size: 19),
                          ),
                        ),
                      )
                    : null,
                suffixIconConstraints: const BoxConstraints.tightFor(
                  width: 44,
                  height: 44,
                ),
                filled: true,
                fillColor: ink.withValues(alpha: .06),
                isDense: true,
                hintStyle: faint,
                prefixIcon: WpGlyph(Icons.search, size: tv ? 30 : 18),
                prefixIconConstraints: BoxConstraints(
                  minHeight: tv ? 68 : 48,
                  minWidth: tv ? 68 : 44,
                ),
                contentPadding: const EdgeInsets.only(right: 8),
                border: OutlineInputBorder(
                  borderSide: BorderSide.none,
                  borderRadius: BorderRadius.circular(tv ? 34 : 24),
                ),
              ),
            ),
          ),
        ),
        if (!phone && search.text.isNotEmpty)
          circle(w.notesClearSearch, Icons.close, clear, size: tv ? 64 : 44),
      ],
    );
    return MediaQuery.withClampedTextScaling(maxScaleFactor: 1.4, child: field);
  }
}

String filterLabel(ReaderStrings w, NoteFilter filter) => switch (filter) {
  NoteFilter.all => w.notesAllTypes,
  NoteFilter.highlight => w.notesKindHighlights,
  NoteFilter.note => w.notesKindNotes,
  NoteFilter.quote => w.notesKindQuotes,
  NoteFilter.question => w.notesKindQuestions,
  NoteFilter.pinned => w.notesPinned,
  NoteFilter.study => w.aiFeatureStudy,
  NoteFilter.due => w.notesFilterDue,
  NoteFilter.unplaced => w.notesFilterUnplaced,
};

class NoteBrowser extends StatelessWidget {
  const NoteBrowser(
    this.session,
    this.index, {
    required this.search,
    required this.split,
    required this.focus,
    required this.open,
    required this.peek,
    this.hold,
    required this.tag,
    this.chosen,
    this.leading,
    super.key,
  });
  final LibrarySession session;
  final NotebookIndex index;
  final NoteSearch? search;
  final Set<String>? chosen;
  final Widget? leading;
  final bool split;
  final Json? focus;
  final NoteHold? hold;
  final ValueChanged<Json> open, peek;
  final ValueChanged<String> tag;

  Future<void> filters(BuildContext context, bool books) async {
    unawaited(index.load(all: true));
    final anchored = displayOf(context).readerChrome;
    final choices = ListenableBuilder(
      listenable: index,
      builder: (c, _) {
        final w = c.words;
        void choose(NoteFilter value, String? source) {
          index.narrow(value, source);
          Navigator.pop(c);
        }

        final rows = index.base;
        final kinds = {for (final e in rows) e.category.name};
        if (anchored) {
          return GlassMenuChoices<VoidCallback>([
            if (books) ...[
              GlassMenuItem(
                () => choose(NoteFilter.all, null),
                w.notesAllBooks,
                null,
                checked: index.source == null,
              ),
              for (final book in index.sources)
                GlassMenuItem(
                  () => choose(NoteFilter.all, book.source),
                  book.book,
                  null,
                  checked: index.source == book.source,
                  detail: '${index.catalog.sources[book.source]!.length}',
                ),
            ] else ...[
              for (final item in NoteFilter.values)
                if (item == NoteFilter.all ||
                    item == index.filter ||
                    kinds.contains(item.name))
                  GlassMenuItem(
                    () => choose(item, index.source),
                    filterLabel(w, item),
                    null,
                    checked: index.filter == item,
                    detail:
                        '${item == NoteFilter.all ? rows.length : rows.where((n) => n.category.name == item.name).length}',
                  ),
              if (index.catalog.tags.isNotEmpty) ...[
                null,
                GlassMenuItem.submenu(w.notesTagsEverywhere, Icons.tag, [
                  for (final name in index.catalog.tags)
                    GlassMenuItem(
                      () {
                        Navigator.pop(c);
                        tag(name);
                      },
                      '#$name',
                      null,
                    ),
                ]),
              ],
            ],
          ], choose: (run) => run());
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            text(
              books ? w.notesAllBooks : w.notesShow,
              22,
              bold: true,
              phone: PhoneText.lead,
            ),
            gap(12),
            if (books) ...[
              ListTile(
                title: Text(w.notesAllBooks),
                selected: index.source == null,
                onTap: () => choose(NoteFilter.all, null),
              ),
              for (final book in index.sources)
                ListTile(
                  title: Text(book.book),
                  subtitle: Text(
                    w.notesEntriesCount(
                      index.catalog.sources[book.source]!.length,
                      index.catalog.sources[book.source]!.length,
                    ),
                  ),
                  selected: index.source == book.source,
                  onTap: () => choose(NoteFilter.all, book.source),
                ),
            ] else ...[
              for (final item in NoteFilter.values)
                if (item == NoteFilter.all ||
                    item == index.filter ||
                    kinds.contains(item.name))
                  ListTile(
                    title: Text(filterLabel(w, item)),
                    trailing: Text(
                      '${item == NoteFilter.all ? rows.length : rows.where((n) => n.category.name == item.name).length}',
                    ),
                    selected: index.filter == item,
                    onTap: () => choose(item, index.source),
                  ),
              if (index.catalog.tags.isNotEmpty) ...[
                gap(12),
                text(
                  w.notesTagsEverywhere,
                  16,
                  bold: true,
                  phone: PhoneText.body,
                ),
                gap(10),
                Wrap(
                  spacing: 10,
                  runSpacing: 10,
                  children: [
                    for (final name in index.catalog.tags)
                      action('#$name', null, () {
                        Navigator.pop(c);
                        tag(name);
                      }),
                  ],
                ),
              ],
            ],
            if (index.loading) const LinearProgressIndicator(),
          ],
        );
      },
    );
    if (anchored) {
      await showGlassPopover<void>(
        context,
        dismiss: context.words.commonClose,
        origin: AlignmentDirectional.topCenter,
        width: MenuLook.widthOf(context),
        builder: (_) => choices,
      );
    } else {
      await showPanel<void>(context, choices);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch, w = context.words;
    final waiting = tv ? 0 : session.notes.queue?.waiting.length ?? 0;
    final reviews = session.notebook.reviews?.storage.items.length ?? 0;
    final count = index.visible.length,
        multiple = index.catalog.sources.length > 1;
    final stacked = stacksRows(context);
    Widget filter(String label, bool books, bool on, {bool named = false}) {
      final shown = Builder(
        builder: (anchor) => Press(
          label,
          () => filters(anchor, books),
          Container(
            padding: EdgeInsets.symmetric(horizontal: tv ? 24 : 16),
            alignment: Alignment.centerLeft,
            constraints: BoxConstraints(minHeight: tv ? 68 : 46),
            decoration: on
                ? pane(fill: Tones.of(context).ink.withValues(alpha: .14))
                : null,
            child: Row(
              children: [
                Expanded(
                  child: named
                      ? text(label, tv ? 24 : 15, lines: 1)
                      : FitLine(text(label, tv ? 24 : 15, lines: 1)),
                ),
                WpGlyph(Icons.keyboard_arrow_down_rounded, size: tv ? 28 : 18),
              ],
            ),
          ),
          menu: true,
        ),
      );
      return stacked ? shown : Expanded(child: shown);
    }

    final choices = Flex(
      direction: stacked ? Axis.vertical : Axis.horizontal,
      crossAxisAlignment: stacked
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      spacing: tv ? 14 : 8,
      children: [
        if (multiple)
          filter(
            index.book ?? w.notesAllBooks,
            true,
            index.source != null,
            named: index.book != null,
          ),
        filter(
          filterLabel(w, index.filter),
          false,
          index.filter != NoteFilter.all,
        ),
        if (index.pins.ids.isNotEmpty || index.filter == NoteFilter.pinned)
          circle(
            index.filter == NoteFilter.pinned
                ? w.notesShowAll
                : w.notesShowPinned,
            Icons.bookmark_border,
            () => index.narrow(
              index.filter == NoteFilter.pinned
                  ? NoteFilter.all
                  : NoteFilter.pinned,
              index.source,
            ),
            primary: index.filter == NoteFilter.pinned,
            size: tv ? 62 : 44,
          )
        else if (!multiple)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: text(
              w.notesResultsCount(count, count),
              tv ? 24 : 15,
              color: muted,
              lines: 1,
            ),
          ),
      ],
    );
    Widget notes(Widget? above) => NoteList(
      index,
      open,
      hold: hold,
      session: session,
      chosen: chosen,
      leading: waiting == 0 && reviews == 0 && above == null
          ? leading
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                ?above,
                if (reviews > 0)
                  text(
                    w.notesReviewsWaiting(reviews, reviews),
                    tv ? 23 : 14,
                    color: muted,
                    phone: PhoneText.second,
                  ),
                if (waiting > 0)
                  text(
                    w.notesNotesWaiting(waiting, waiting),
                    14,
                    color: muted,
                    phone: PhoneText.second,
                  ),
                ?leading,
              ],
            ),
      selected: split ? focus : null,
      onHover: tv ? peek : null,
    );
    if (PageTop.of(context) != null) return notes(choices);
    return LayoutBuilder(
      builder: (context, box) {
        final small = box.maxHeight < (tv ? 320 : 185);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: tv ? 14 : 8,
          children: [
            if (search != null && box.maxHeight >= 66) search!,
            if (!small) choices,
            Expanded(child: notes(null)),
          ],
        );
      },
    );
  }
}
