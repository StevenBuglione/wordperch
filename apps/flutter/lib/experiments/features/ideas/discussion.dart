import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import '../accounts/profile.dart';
import '../ask/composer.dart';
import '../ask/conversations.dart';
import '../ask/voice.dart';
import '../library/covers.dart';
import 'content.dart';
import 'discovery.dart';
import 'visual.dart';

class Discussion extends StatefulWidget {
  const Discussion(this.d, this.frame, {super.key});
  final Display d;
  final Discovery frame;
  @override
  State<Discussion> createState() => _Discussion();
}

class _Discussion extends State<Discussion> {
  final draft = TextEditingController();
  late final nav = context.read<AppNavigation>();
  late bool voice = f.page == Destination.livevoice;
  Discovery get f => widget.frame;
  Display get d => widget.d;
  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  void visit(Discovery next) {
    setState(() => voice = false);
    nav.go(next.page, idea: next);
  }

  void ask(String q) {
    final prompt = q.trim();
    if (prompt.isEmpty) return;
    final route = destinationFor(prompt);
    if (route == null) {
      options();
      return;
    }
    draft.clear();
    visit(f.child(route, question: prompt));
  }

  void save() {
    if (d.couch) {
      nav.go(Destination.discoveries);
      return;
    }
    unawaited(
      sheet(
        context,
        'Save discovery',
        _Save(f, (value) {
          nav.data.discoveries.insert(0, (title: value, state: f.copy()));
          ScaffoldMessenger.of(
            context,
          ).showSnackBar(const SnackBar(content: Text('Saved to Discoveries')));
        }),
      ),
    );
  }

  void options() => sheet(
    context,
    'Explore together',
    Column(
      children: [
        option(
          context,
          'Story map',
          Icons.people_outline,
          () => visit(f.child(Destination.ideas)),
        ),
        option(
          context,
          'Compare books',
          Icons.menu_book,
          () => visit(f.child(Destination.contrast)),
        ),
        option(
          context,
          'Try a model',
          Icons.show_chart,
          () => visit(f.child(Destination.simulate)),
        ),
        option(
          context,
          'Make a draft',
          Icons.edit_note,
          () => visit(f.child(Destination.manuscript)),
        ),
        option(
          context,
          'Saved discoveries',
          Icons.bookmark_outline,
          () => visit(f.child(Destination.discoveries)),
        ),
        option(
          context,
          'Suggestion controls',
          Icons.tune,
          () => visit(f.child(Destination.nudge)),
        ),
        option(
          context,
          'Return to reading',
          Icons.auto_stories_outlined,
          nav.returnToReading,
        ),
      ],
    ),
  );
  void models() => sheet(
    context,
    'Sample model',
    Column(
      children: [
        for (final (i, m) in assistantModels.indexed)
          option(context, m.$1, Icons.auto_awesome_outlined, () {
            context.read<Profile>().choose('manual', i + 1);
            setState(() => nav.data.model = m.$1);
          }, selected: nav.data.model == m.$1),
      ],
    ),
  );
  @override
  Widget build(BuildContext context) {
    final key = MediaQuery.viewInsetsOf(context).bottom > 0;
    final paused = d.short && key;
    final tv = d.couch;
    final margin = d.mobile ? d.side + 16 : d.gutter;
    final visual = IdeaVisual(d, f, visit, save, () => setState(() {}));
    final buttons = Wrap(
      spacing: 9,
      runSpacing: 9,
      children: [
        for (final (i, (label, dest, prompt)) in f.next.indexed)
          action(
            label,
            null,
            () => visit(f.child(dest, question: prompt)),
            primary: tv && i == 0,
            first: tv && i == 0,
            tv: tv,
          ),
      ],
    );
    final composer = Composer(
      d,
      draft,
      options,
      models,
      () => setState(() => voice = true),
      ask,
      true,
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(nav.data.book, dim: .87),
        Padding(
          padding: EdgeInsets.fromLTRB(
            margin,
            d.top,
            margin,
            key
                ? 8
                : d.mobile
                ? d.footer
                : d.bottom + 12,
          ),
          child: Column(
            children: [
              if (!paused)
                Row(
                  children: [
                    circle(
                      'Back',
                      Icons.chevron_left,
                      nav.back,
                      flat: true,
                      size: tv ? 70 : 44,
                    ),
                    gap(8),
                    Expanded(
                      child: Row(
                        mainAxisAlignment: d.mobile || tv
                            ? MainAxisAlignment.start
                            : MainAxisAlignment.center,
                        children: [
                          if (!d.mobile && !f.model) ...[
                            Jacket(nav.data.book, tv ? 45 : 32),
                            gap(10),
                          ],
                          Flexible(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                text(
                                  f.model
                                      ? 'The Reader’s Club'
                                      : f.origin.title,
                                  d.meta,
                                  bold: true,
                                  lines: 1,
                                ),
                                text(
                                  f.model
                                      ? 'Chapter 4'
                                      : 'Through Chapter ${nav.data.chapter + 1}',
                                  d.meta * .85,
                                  color: muted,
                                  lines: 1,
                                ),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ),
                    if (tv)
                      circle(
                        'Use phone',
                        Icons.smartphone,
                        () => nav.go(Destination.pairDevice),
                        size: 66,
                      ),
                    circle(
                      'Save discovery',
                      Icons.bookmark_outline,
                      save,
                      flat: true,
                      size: tv ? 66 : 44,
                    ),
                    circle(
                      'More ideas',
                      Icons.more_horiz,
                      options,
                      flat: true,
                      size: tv ? 66 : 44,
                    ),
                  ],
                ),
              Expanded(
                child: Center(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: tv ? 1580 : 720),
                    child: SingleChildScrollView(
                      padding: EdgeInsets.symmetric(vertical: d.short ? 6 : 22),
                      child: tv
                          ? Row(
                              children: [
                                Expanded(
                                  child: Column(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.start,
                                    children: [
                                      _Response(d, f, visit),
                                      gap(22),
                                      buttons,
                                    ],
                                  ),
                                ),
                                gap(88),
                                Expanded(child: visual),
                              ],
                            )
                          : Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                _Response(d, f, visit),
                                gap(12),
                                visual,
                                gap(14),
                                buttons,
                              ],
                            ),
                    ),
                  ),
                ),
              ),
              if (tv)
                Wrap(
                  spacing: 12,
                  children: [
                    action('Ask a follow-up', Icons.add, options, tv: true),
                    circle(
                      'Start voice',
                      Icons.graphic_eq,
                      () => setState(() => voice = true),
                      primary: true,
                      size: 66,
                    ),
                  ],
                )
              else
                composer,
            ],
          ),
        ),
        if (voice)
          VoiceSample(
            d,
            () => setState(() => voice = false),
            () => visit(
              f.child(Destination.kinship, question: 'Who is her mother?'),
            ),
          ),
      ],
    );
  }
}

class _Response extends StatelessWidget {
  const _Response(this.d, this.f, this.visit);
  final Display d;
  final Discovery f;
  final ValueChanged<Discovery> visit;
  @override
  Widget build(BuildContext context) {
    final question = f.prompt.isEmpty ? f.title : f.prompt;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (d.couch)
          text(question, 58, book: true, height: 1.14)
        else
          Align(
            alignment: Alignment.centerRight,
            child: Container(
              decoration: pane(radius: 20),
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 11),
              child: text(question, 16),
            ),
          ),
        gap(16),
        text(
          f.response,
          d.couch
              ? 31
              : d.mobile
              ? 17
              : 20,
          height: 1.42,
        ),
        if (!{
          Destination.discoveries,
          Destination.nudge,
          Destination.proof,
          Destination.research,
        }.contains(f.page))
          action(
            f.cite(f.reference).$1,
            Icons.menu_book,
            () => visit(f.child(Destination.proof)),
            flat: true,
            tint: gold,
            tv: d.couch,
          ),
      ],
    );
  }
}

class _Save extends StatefulWidget {
  const _Save(this.idea, this.save);
  final Discovery idea;
  final ValueChanged<String> save;
  @override
  State<_Save> createState() => _SaveState();
}

class _SaveState extends State<_Save> {
  late final field = TextEditingController(text: widget.idea.title);
  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      TextField(
        controller: field,
        decoration: const InputDecoration(labelText: 'Discovery name'),
      ),
      gap(18),
      action('Save', Icons.bookmark_outline, () {
        if (field.text.trim().isEmpty) return;
        widget.save(field.text.trim());
        Navigator.pop(context);
      }, primary: true),
    ],
  );
}
