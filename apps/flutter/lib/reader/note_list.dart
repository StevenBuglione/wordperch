import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../domain/note_facts.dart';
import '../domain/proposal/local.dart';
import '../kit.dart';
import '../ui/unbroken.dart';
import '../ui/worded_end.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'components.dart';
import 'cover_slot.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'notebook_index.dart';
import 'notes/hold.dart';
import 'notes/placed.dart';
import 'page_top.dart';
import 'phone_chrome.dart';

class NoteList extends StatelessWidget {
  const NoteList(
    this.index,
    this.open, {
    this.selected,
    this.chosen,
    this.leading,
    this.session,
    this.compact = false,
    this.recent = false,
    this.onHover,
    this.select,
    this.hold,
    super.key,
  });
  final NotebookIndex index;
  final LibrarySession? session;
  final ValueChanged<Json> open;
  final ValueChanged<Json>? onHover, select;
  final NoteHold? hold;
  final Json? selected;
  final Set<String>? chosen;
  final Widget? leading;
  final bool compact, recent;
  @override
  Widget build(BuildContext context) {
    final list = index.visible;
    final tv = displayOf(context).couch;
    final dense =
        compact ||
        StyleScope.of(
              context,
            )?.settings.chrome.enabled('compactNotes', fallback: false) ==
            true;
    final clearance = PhoneChrome.clearanceOf(context);
    final place = PageStorageKey((
      'notes',
      compact,
      index.source,
      index.filter,
      index.search,
    ));
    final count = list.length + (leading == null ? 1 : 2);
    Widget? item(BuildContext c, int row) {
      if (leading != null && row == 0) return leading;
      final i = leading == null ? row : row - 1;
      if (i == list.length) {
        if (index.loading) {
          return const Center(
            child: Padding(
              padding: EdgeInsets.all(16),
              child: CircularProgressIndicator.adaptive(),
            ),
          );
        }
        if (index.error != null) {
          return Notice(humanError(index.error!), retry: index.load);
        }
        if (index.more) {
          return action(
            context.words.clientLoadMore,
            Icons.expand_more,
            index.load,
            tv: tv,
          );
        }
        return list.isEmpty
            ? Notice(
                index.filtering
                    ? context.words.clientNoMatchingNotes
                    : context.words.clientSelectAPassageWhileReadingToKeep,
              )
            : gap(32);
      }
      final n = list[i];
      final note = index.catalog.byId[n['id']]!;
      final same = i > 0 && list[i - 1]['bookId'] == n['bookId'];
      final active = selected?['id'] == note.id;
      final allowed = selectable(note);
      if (recent && chosen != null && !allowed && session != null) {
        return Semantics(
          enabled: false,
          child: _RecentNote(
            session!,
            note,
            compact: dense,
            pinned: index.pins.ids.contains(note.id),
          ),
        );
      }
      final pinned = index.pins.ids.contains(note.id);
      final deeds = chosen == null ? hold?.call(n) : null;
      Widget face({bool lined = true}) => recent && session != null
          ? _RecentNote(
              session!,
              note,
              lined: lined,
              compact: dense && displayOf(c).mobile,
              checked: chosen?.contains(note.id),
              pinned: pinned,
            )
          : _NoteRow(
              note,
              session,
              dense: dense,
              same: same,
              active: active,
              checked: chosen?.contains(note.id),
              pinned: pinned,
            );
      return Focus(
        key: ValueKey(note.id),
        canRequestFocus: false,
        onFocusChange: (focus) {
          if (focus) onHover?.call(n);
        },
        child: Semantics(
          selected: chosen == null ? active : null,
          checked: chosen?.contains(note.id),
          child: Builder(
            builder: (row) => Press(
              '${note.name} ${note.shelfIn(context.words)}',
              () => open(n),
              face(),
              onLongPress: deeds != null
                  ? () => unawaited(
                      holdNote(
                        row,
                        note,
                        deeds,
                        pinned: pinned,
                        lifted: face(lined: false),
                      ),
                    )
                  : select == null || !allowed
                  ? null
                  : () => select!(n),
              radius: tv ? 24 : 18,
            ),
          ),
        ),
      );
    }

    if (PageTop.of(context) case final top?) {
      return ReachTop(
        heading: top.heading,
        held: top.held,
        (context, status) => CustomScrollView(
          key: place,
          clipBehavior: Clip.none,
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          slivers: [
            ...top.slivers(status),
            SliverPadding(
              padding: EdgeInsets.only(bottom: clearance),
              sliver: SliverList.builder(itemCount: count, itemBuilder: item),
            ),
          ],
        ),
      );
    }
    return ListView.builder(
      padding: clearance > 0 ? EdgeInsets.only(bottom: clearance) : null,
      key: place,
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      itemCount: count,
      itemBuilder: item,
    );
  }
}

class NoteCover extends StatelessWidget {
  const NoteCover(this.session, this.note, this.width, {super.key});
  final LibrarySession session;
  final NoteFacts note;
  final double width;
  @override
  Widget build(BuildContext context) {
    return CoverSlot(
      session,
      CoverRef(id: note.source, title: note.book),
      Size(width, width * 1.5),
      (context, size) => ClipRRect(
        borderRadius: BorderRadius.circular(6),
        child: SizedBox.fromSize(
          size: size,
          child: CoverImage(
            session,
            note.source,
            width: size.width,
            height: size.height,
            fallback: ColoredBox(
              color: Tones.of(context).surface(context),
              child: Padding(
                padding: const EdgeInsets.all(5),
                child: Align(
                  alignment: AlignmentDirectional.bottomStart,
                  child: MediaQuery.withNoTextScaling(
                    child: text(note.book, width * .15, lines: 3, book: true),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _NoteRow extends StatelessWidget {
  const _NoteRow(
    this.n,
    this.session, {
    required this.dense,
    required this.same,
    required this.active,
    required this.pinned,
    required this.checked,
  });
  final NoteFacts n;
  final LibrarySession? session;
  final bool dense, same, active, pinned;
  final bool? checked;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch, t = Tones.of(context);
    final hasCover = !dense && session != null && n.note['bookId'] != null;
    final width = tv ? 64.0 : 45.0;
    final tall = !tv && stacksRows(context);
    final icon = switch (n.category) {
      NoteCategory.highlight => Icons.border_color_outlined,
      NoteCategory.note => Icons.sticky_note_2_outlined,
      NoteCategory.question => Icons.help_outline_rounded,
      NoteCategory.quote => Icons.format_quote,
    };
    return Container(
      padding: EdgeInsets.symmetric(
        horizontal: tv
            ? 20
            : d.mobile
            ? 3
            : 15,
        vertical: dense
            ? 9
            : tv
            ? 21
            : 15,
      ),
      decoration: BoxDecoration(
        color: active ? t.ink.withValues(alpha: .165) : null,
        borderRadius: BorderRadius.circular(tv ? 24 : 18),
      ),
      child: _Beside(
        stacked: tall && hasCover && !same,
        spacing: tv ? 22 : 15,
        children: [
          if (checked != null)
            WpGlyph(
              checked! ? Icons.check_circle : Icons.radio_button_unchecked,
              size: 24,
              color: t.ink,
            ),
          if (hasCover)
            same
                ? SizedBox(
                    width: width,
                    child: WpGlyph(
                      icon,
                      size: tv ? 28 : 20,
                      color: t.secondary,
                    ),
                  )
                : NoteCover(session!, n, width),
          Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: tv ? 10 : 6,
            children: [
              Row(
                spacing: tv ? 10 : 6,
                children: [
                  if (!same || !hasCover)
                    WpGlyph(icon, size: tv ? 24 : 15, color: t.secondary),
                  Expanded(
                    child: text(
                      [
                        n.book,
                        if (n.location.isNotEmpty) n.placeIn(context.words),
                      ].join('  ·  '),
                      tv ? 22 : 13,
                      lines: tall ? null : 1,
                      color: muted,
                    ),
                  ),
                  if (pinned)
                    WpGlyph(
                      Icons.bookmark,
                      size: tv ? 25 : 15,
                      semanticLabel: context.words.notesPinned,
                    ),
                ],
              ),
              Unbroken.of(
                context,
                Text(
                  n.brief,
                  style:
                      type(
                        tv ? 29 : onPhone(context, 17, dense ? 16 : 18),
                        color: t.ink,
                        book: !dense,
                        height: 1.28,
                      ).copyWith(
                        fontStyle: n.category == NoteCategory.highlight
                            ? FontStyle.italic
                            : null,
                      ),
                  maxLines: tall
                      ? null
                      : dense
                      ? 1
                      : 2,
                  overflow: tall ? null : TextOverflow.ellipsis,
                ),
              ),
              if (n.author.isNotEmpty)
                text(
                  context.words.notesAddedBy(n.author),
                  tv ? 22 : 13,
                  lines: tall ? null : 2,
                  color: muted,
                ),
              if (n.elsewhere)
                text(
                  context.words.notesAnchoredElsewhere,
                  tv ? 22 : 13,
                  color: muted,
                ),
            ],
          ),
          if (d.mobile && !dense && checked == null && !tall)
            WpGlyph(Icons.chevron_right, size: 16, color: t.secondary),
        ],
      ),
    );
  }
}

class _Beside extends StatelessWidget {
  const _Beside({
    required this.stacked,
    required this.spacing,
    required this.children,
  });
  final bool stacked;
  final double spacing;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final words = children.indexWhere((child) => child is Column);
    if (!stacked) {
      return Row(
        spacing: spacing,
        children: [
          for (final (i, child) in children.indexed)
            i == words ? Expanded(child: child) : child,
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Row(
          spacing: spacing,
          children: [
            for (final (i, child) in children.indexed)
              if (i != words) child,
          ],
        ),
        children[words],
      ],
    );
  }
}

class _RecentNote extends StatelessWidget {
  const _RecentNote(
    this.session,
    this.note, {
    required this.pinned,
    required this.compact,
    this.checked,
    this.lined = true,
  });
  final bool? checked;
  final bool compact, lined;
  final LibrarySession session;
  final NoteFacts note;
  final bool pinned;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch, tall = !tv && stacksRows(context);
    return Container(
      padding: EdgeInsets.symmetric(
        vertical: tv
            ? 21
            : compact
            ? 9
            : d.mobile
            ? 15
            : 16,
        horizontal: tv ? 18 : 2,
      ),
      decoration: BoxDecoration(
        border: Border(
          bottom: BorderSide(
            width: .6,
            color: Tones.of(context).ink.withValues(alpha: lined ? .18 : 0),
          ),
        ),
      ),
      child: _Beside(
        stacked: tall,
        spacing: tv ? 30 : 16,
        children: [
          Stack(
            clipBehavior: Clip.none,
            children: [
              NoteCover(
                session,
                note,
                tv
                    ? 76
                    : compact
                    ? 34
                    : d.sidePanels
                    ? (d.h * .06).clamp(50.0, 60.0)
                    : 50,
              ),
              PositionedDirectional(
                end: -5,
                bottom: -4,
                child: AnimatedScale(
                  scale: checked == null
                      ? 0
                      : checked!
                      ? 1.15
                      : 1,
                  curve: curve,
                  duration: motion(context, 210),
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: checked == true
                          ? GlassSurface.selection(context)
                          : Tones.of(context).canvas,
                      border: Border.all(
                        width: 1.8,
                        color: checked == true
                            ? Tones.of(context).canvas
                            : Tones.of(context).ink,
                      ),
                    ),
                    child: SizedBox.square(
                      dimension: 19,
                      child: checked == true
                          ? WpGlyph(
                              Icons.check,
                              size: 15,
                              color: Tones.of(context) == Tones.contrast
                                  ? Colors.black
                                  : Colors.white,
                            )
                          : null,
                    ),
                  ),
                ),
              ),
            ],
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 4,
            children: [
              text(
                note.name,
                tv
                    ? 32
                    : d.mobile
                    ? compact
                          ? 17
                          : 20
                    : 21,
                bold: true,
                tracking: -.45,
                lines: tall ? null : 2,
              ),
              text(
                note.shelfIn(context.words),
                tv
                    ? 25
                    : d.mobile && !compact
                    ? 17
                    : 16,
                phone: compact ? PhoneText.second : PhoneText.body,
                lines: tall ? null : 2,
                color: muted,
              ),
              if (note.author.isNotEmpty)
                text(
                  context.words.notesAddedBy(note.author),
                  tv ? 22 : 14,
                  lines: tall ? null : 2,
                  color: muted,
                  phone: PhoneText.second,
                ),
              if (note.elsewhere)
                text(
                  context.words.notesAnchoredElsewhere,
                  tv ? 22 : 14,
                  color: muted,
                  phone: PhoneText.second,
                ),
            ],
          ),
          if (pinned)
            WpGlyph(
              Icons.bookmark,
              size: tv ? 25 : 17,
              semanticLabel: context.words.notesPinned,
            ),
        ],
      ),
    );
  }
}
