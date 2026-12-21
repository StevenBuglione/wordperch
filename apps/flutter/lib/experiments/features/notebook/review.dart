import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/editor/paper.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import '../library/covers.dart';

class NoteReview extends StatefulWidget {
  const NoteReview(this.d, {super.key, required this.conflict});
  final Display d;
  final bool conflict;
  @override
  State<NoteReview> createState() => _Review();
}

class _Review extends State<NoteReview> {
  bool rename = false;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, widget.d);
    final d = c.d;
    final p = c.nav.data.selected;
    final compared = p.proposal(conflict: widget.conflict);
    final a = c.quote('Your words', p.body.text);
    final b = c.quote(
      widget.conflict
          ? 'From another device'
          : p.body.selection.isCollapsed
          ? 'Suggested wording'
          : 'Suggested edit to selection',
      compared,
    );
    void editor() {
      if (!c.nav.returnTo(Destination.editor)) c.nav.open(Scene.blank);
    }

    return NoteStage(
      d,
      widget.conflict ? 'Compare drafts' : 'Review changes',
      [
        text(
          '${books[p.book].title}   /   Chapter ${p.chapter}',
          16,
          color: gold,
        ),
        text(
          p.title.text.isEmpty ? 'Untitled' : p.title.text,
          d.mobile ? 31 : 46,
          book: true,
        ),
        if (d.split || d.short)
          IntrinsicHeight(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(child: a),
                gap(16),
                Expanded(child: b),
              ],
            ),
          )
        else ...[
          a,
          b,
        ],
        if (!widget.conflict && p.book == 0 && p.body.selection.isCollapsed)
          ToolRow(
            d,
            'Also change the title',
            () => setState(() => rename = !rename),
            subtitle: 'When waiting means trust',
            checked: rename,
          ),
      ],
      footer: Wrap(
        spacing: 12,
        runSpacing: 8,
        alignment: WrapAlignment.spaceBetween,
        children: [
          action('Keep mine', Icons.close, editor, flat: true),
          action(
            widget.conflict ? 'Use other draft' : 'Apply wording',
            null,
            () {
              p.revise(
                compared,
                name: rename ? 'When waiting means trust' : null,
              );
              editor();
            },
            primary: true,
          ),
        ],
      ),
    );
  }
}

class NoteActivity extends StatefulWidget {
  const NoteActivity(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  State<NoteActivity> createState() => _Activity();
}

class _Activity extends State<NoteActivity> {
  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final c = Controls(context, d);
    final s = c.nav.data;
    final p = s.selected;
    final old =
        p.previous ??
        (p == s.original
            ? (
                title: p.title.text,
                text: 'Jory waited, even after his watch ended.',
                document: Paper.text(
                  'Jory waited, even after his watch ended.',
                ).encode(),
              )
            : null);
    void editor() {
      if (!c.nav.returnTo(Destination.editor)) c.nav.open(Scene.blank);
    }

    final history = widget.page == Destination.revisions;
    final suggest = widget.page == Destination.suggestions;
    return NoteStage(
      d,
      history
          ? 'Earlier drafts'
          : suggest
          ? 'Suggestions'
          : 'Sync status',
      [
        Row(
          children: [
            Jacket(p.book, d.short ? 40 : 70),
            gap(16),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(books[p.book].title, 16, color: gold),
                  gap(8),
                  text(
                    p.title.text.isEmpty ? 'Untitled' : p.title.text,
                    d.mobile ? 27 : 38,
                    book: true,
                  ),
                ],
              ),
            ),
          ],
        ),
        if (history) ...[
          c.quote('Current draft', p.body.text),
          if (old != null) ...[
            c.quote('Previous draft', old.text),
            c.button('Restore earlier draft', () {
              if (p.previous != null) {
                p.restore();
              } else {
                p.revise(old.text, name: old.title);
              }
              editor();
            }, Icons.undo),
          ] else
            c.note('This is the first draft.'),
          c.link(Destination.conflict, null, Icons.history, 'Compare changes'),
        ] else if (suggest) ...[
          if (!p.dismissed) ...[
            c.quote('Suggested wording', p.proposal()),
            c.button('Review changes', () => c.nav.go(Destination.propose)),
          ],
          ToolRow(
            d,
            p.dismissed ? 'Undo dismissal' : 'Dismiss',
            () => setState(() => p.dismissed = !p.dismissed),
            icon: p.dismissed ? Icons.undo : Icons.close,
          ),
          c.link(Destination.revisions, null, Icons.history, 'Earlier drafts'),
        ] else ...[
          c.quote(
            p.synced ? 'In sync' : 'Waiting for a connection',
            p.body.text,
          ),
          if (!p.synced)
            c.button(
              'Retry sync',
              () => setState(() => p.synced = true),
              Icons.sync,
            ),
          c.link(Destination.conflict, null, Icons.history),
        ],
        ToolRow(d, 'Continue writing', editor, icon: Icons.edit_outlined),
      ],
    );
  }
}

class NoteStage extends StatelessWidget {
  const NoteStage(
    this.d,
    this.title,
    this.children, {
    super.key,
    this.actions = const [],
    this.footer,
  });
  final Display d;
  final String title;
  final List<Widget> children, actions;
  final Widget? footer;
  @override
  Widget build(BuildContext context) => Center(
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 1110),
      child: Padding(
        padding: EdgeInsets.fromLTRB(d.gutter, d.top, d.gutter, d.bottom + 8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              height: d.short ? 52 : 82,
              child: Row(
                children: [
                  circle(
                    'Back',
                    Icons.chevron_left,
                    context.read<AppNavigation>().back,
                    flat: true,
                  ),
                  gap(6),
                  Expanded(
                    child: text(
                      title,
                      d.mobile ? 24 : 30,
                      book: true,
                      lines: 1,
                    ),
                  ),
                  ...actions,
                ],
              ),
            ),
            Expanded(
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(vertical: d.short ? 4 : 22),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final w in children) ...[w, gap(16)],
                  ],
                ),
              ),
            ),
            ?footer,
          ],
        ),
      ),
    ),
  );
}
