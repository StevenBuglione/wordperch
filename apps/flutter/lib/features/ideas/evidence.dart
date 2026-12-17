import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../../app/destination.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../../ui/controls.dart';
import '../library/covers.dart';
import '../../catalog/samples.dart';
import 'discovery.dart';

class Evidence extends StatelessWidget {
  const Evidence(this.d, this.f, this.visit, this.redraw, {super.key});
  final Display d;
  final Discovery f;
  final ValueChanged<Discovery> visit;
  final VoidCallback redraw;
  void source(int id) => visit(f.child(Destination.proof, source: id));
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final selected = f.family ? 2 : 1;
    final person = people[selected];
    final evidence = f.later ? 2 : person.source;
    final (title, passage) = f.cite(f.reference);
    return switch (f.page) {
      Destination.ideas || Destination.handset || Destination.livevoice => Row(
        children: [
          for (final i in [2, 0, 1])
            Expanded(
              child: Press(
                people[i].name,
                () => visit(
                  i == 0
                      ? f.child(
                          Destination.threadline,
                          question: 'How did this unfold?',
                        )
                      : f.child(
                          Destination.kinship,
                          question: i == 2
                              ? 'Who taught her?'
                              : 'Why did Mara trust Jory?',
                        ),
                ),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _Symbol(d, i),
                    gap(10),
                    text(people[i].name, d.couch ? 42 : 22, book: true),
                    text(
                      ['Daughter', 'Gatekeeper', 'Mother'][i],
                      d.meta * .95,
                      color: muted,
                    ),
                  ],
                ),
                radius: 16,
              ),
            ),
        ],
      ),
      Destination.kinship => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Press(
            person.name,
            () => source(person.source),
            Container(
              padding: EdgeInsets.all(d.meta),
              decoration: pane(radius: 22, fill: const Color(0xa4112a2b)),
              child: Row(
                children: [
                  _Symbol(d, selected),
                  gap(18),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(person.name, d.couch ? 62 : 34, book: true),
                        text(person.role, d.meta),
                        gap(7),
                        text(
                          'Chapter ${moments[person.source].chapter}',
                          d.meta,
                          color: gold,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            radius: 22,
          ),
          if (f.evidence) ...[
            gap(10),
            ToolRow(
              d,
              f.later
                  ? 'Chapter 7'
                  : 'Chapter ${moments[person.source].chapter}',
              () {
                f.later = !f.later;
                redraw();
              },
              value: f.later ? 'Later evidence' : 'First evidence',
            ),
            gap(12),
            Press(
              'Read Chapter ${moments[evidence].chapter}',
              () => source(evidence),
              c.quote(
                'Read Chapter ${moments[evidence].chapter}',
                moments[evidence].passage,
              ),
              radius: 18,
            ),
            c.heading('One interpretation'),
            c.note(person.connection),
          ],
          Align(
            alignment: Alignment.centerLeft,
            child: action(
              f.evidence ? 'Hide evidence' : 'Trace this relationship',
              f.evidence ? Icons.remove : Icons.add,
              () {
                f.evidence = !f.evidence;
                redraw();
              },
              flat: true,
              tv: d.couch,
            ),
          ),
        ],
      ),
      Destination.threadline => Column(
        children: [
          for (final (i, m) in moments.indexed) ...[
            ToolRow(
              d,
              m.title,
              () => source(i),
              subtitle: 'Chapter ${m.chapter} · ${m.detail}',
              icon: Icons.circle_outlined,
            ),
            gap(9),
          ],
        ],
      ),
      Destination.fork => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          c.quote('In the book', 'Jory stays. Mara can leave him the key.'),
          gap(10),
          c.quote(
            'What if?',
            'Jory goes home. Mara keeps the key and risks missing the crossing.',
          ),
        ],
      ),
      Destination.contrast => Column(
        children: [
          for (final i in [0, 3]) ...[
            Press(
              f.cite(i).$1,
              () => source(i),
              Container(
                padding: EdgeInsets.all(d.meta),
                decoration: pane(radius: 18),
                child: Row(
                  children: [
                    Jacket(
                      i,
                      d.couch
                          ? 96
                          : d.split
                          ? 81
                          : 54,
                    ),
                    gap(14),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(f.cite(i).$1, d.meta, color: gold),
                          gap(6),
                          text(
                            i == 0
                                ? '“One hour for each line,” she said.'
                                : f.cite(i).$2,
                            d.meta * 1.18,
                            book: true,
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              radius: 18,
            ),
            gap(12),
          ],
        ],
      ),
      Destination.research => Column(
        children: [
          ToolRow(
            d,
            'Preview one search',
            () => visit(f.child(Destination.findings)),
            subtitle: 'Fictional result only',
            icon: Icons.search,
          ),
          action('Keep it in my books', Icons.close, c.nav.back, flat: true),
        ],
      ),
      _ => c.quote(title, passage),
    };
  }
}

class _Symbol extends StatelessWidget {
  const _Symbol(this.d, this.i);
  final Display d;
  final int i;
  @override
  Widget build(BuildContext context) {
    final size = d.couch
        ? 126.0
        : d.mobile
        ? 54.0
        : 80.0;
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        border: Border.all(color: Colors.white24),
        gradient: const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Colors.white24, Colors.white10],
        ),
      ),
      child: WpGlyph(
        [Icons.explore_outlined, Icons.architecture, Icons.map_outlined][i],
        size: size * .53,
        color: white,
      ),
    );
  }
}
