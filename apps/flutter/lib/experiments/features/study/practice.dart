import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../catalog/jacket.dart';
import '../library/covers.dart';
import 'practice_session.dart';

class Practice extends StatelessWidget {
  const Practice(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    if (page == Destination.goal) {
      return ToolPage(
        d,
        'Practice',
        'Small wins',
        'All optional. Keep study quiet when you want to.',
        icon: Icons.star_outline,
        controls: [
          c.toggle('Daily goal', 'Three questions'),
          c.toggle('Show streak'),
          c.toggle('Celebrate progress'),
          c.toggle('Sound'),
          c.toggle('Haptics'),
          c.link(Destination.train, null, Icons.lightbulb_outline),
        ],
      );
    }
    if (page == Destination.train) {
      return ToolPage(
        d,
        'Practice',
        'A few minutes with the book',
        'Pick a challenge or start with three questions.',
        lead: c.covers([0, 3]),
        controls: [
          c.button(
            'Quick quiz',
            () => c.nav.go(Destination.sceneQuiz),
            Icons.lightbulb_outline,
          ),
          c.heading('Explore a skill'),
          for (final drill in drills.keys) c.link(drill),
          c.link(Destination.goal, 'Optional', Icons.star_outline),
        ],
      );
    }
    return ChangeNotifierProvider(
      create: (_) => Attempt(page),
      child: _Challenge(d),
    );
  }
}

class _Challenge extends StatelessWidget {
  const _Challenge(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final a = context.watch<Attempt>();
    final page = a.page;
    final c = Controls(context, d);
    final drill = a.challenge;
    final columns = switch (page) {
      Destination.visual => 3,
      Destination.pairs || Destination.bank || Destination.boolean => 2,
      _ => 1,
    };
    final next = drills.keys
        .skip(drills.keys.toList().indexOf(page) + 1)
        .firstOrNull;
    final selected = a.pairs ? a.matched.length : a.selected.length;
    return StudyStage(
      d,
      label: page.label,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          c.meter(selected / drill.solution.length),
          gap(22),
          text(
            a.title,
            d.couch
                ? 56
                : d.mobile
                ? 28
                : 40,
            book: true,
            height: 1.16,
          ),
          gap(18),
          if (page == Destination.fact) ...[
            c.quote(
              'A World of Tides',
              'The Moon’s pull draws the sea into a slow rise and fall.',
            ),
            gap(12),
          ],
          for (int i = 0; i < drill.choices.length; i += columns) ...[
            Row(
              children: [
                for (int j = 0; j < columns; j++) ...[
                  if (j != 0) gap(d.couch ? 18 : 8),
                  Expanded(child: _Choice(d, i + j)),
                ],
              ],
            ),
            gap(10),
          ],
          Semantics(
            liveRegion: true,
            child: text(
              a.message,
              d.meta * 1.1,
              color: a.solved || a.retry ? gold : muted,
            ),
          ),
          gap(18),
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              if (a.solved)
                c.button(next == null ? 'Done' : 'Next', () {
                  if (next == null && c.nav.returnTo(Destination.train)) return;
                  c.nav.go(next ?? Destination.train);
                }, Icons.arrow_forward),
              if (page != Destination.fact)
                action(
                  'Clue',
                  Icons.menu_book,
                  () => c.nav.go(
                    Destination.scenePassage,
                    id:
                        {
                          Destination.locate,
                          Destination.boolean,
                          Destination.pairs,
                        }.contains(page)
                        ? 1
                        : 0,
                  ),
                  tv: d.couch,
                ),
              if (a.retry && !a.pairs)
                action('Retry', Icons.undo, a.reset, tv: d.couch),
            ],
          ),
        ],
      ),
    );
  }
}

class _Choice extends StatelessWidget {
  const _Choice(this.d, this.i);
  final Display d;
  final int i;
  @override
  Widget build(BuildContext context) {
    final a = context.watch<Attempt>();
    final label = a.challenge.choices[i];
    final mark = a.matched.contains(i);
    final active = a.selected.contains(i) || mark;
    final visual = a.page == Destination.visual;
    final color = active ? gold : white;
    final tile = Container(
      padding: EdgeInsets.symmetric(
        horizontal: d.mobile ? 10 : 18,
        vertical: d.couch ? 24 : 15,
      ),
      decoration: pane(
        radius: 16,
        fill: active ? gold.withValues(alpha: .13) : glass,
        line: active ? gold : Colors.white12,
      ),
      child: Column(
        children: [
          if (visual) ...[
            WpGlyph(
              [
                Icons.key_outlined,
                Icons.map_outlined,
                Icons.door_sliding_outlined,
              ][i],
              size: d.couch ? 90 : 42,
              color: gold,
            ),
            gap(12),
          ],
          Row(
            children: [
              if (mark)
                const WpGlyph(Icons.check, color: gold)
              else if (active && !a.pairs) ...[
                text('${a.selected.indexOf(i) + 1}', d.meta, color: gold),
                gap(8),
              ],
              Expanded(
                child: text(
                  label,
                  d.mobile && visual ? 14 : d.meta * 1.12,
                  book: a.page == Destination.locate,
                  color: color,
                  align: visual ? TextAlign.center : TextAlign.left,
                ),
              ),
            ],
          ),
        ],
      ),
    );
    return Semantics(
      selected: active,
      child: a.solved || mark
          ? tile
          : Press(
              label,
              () => a.choose(i),
              tile,
              first: i == 0 && d.couch,
              radius: 16,
            ),
    );
  }
}

class StudyStage extends StatelessWidget {
  const StudyStage(
    this.d, {
    super.key,
    required this.child,
    this.label = 'The River Gate',
    this.illustrated = false,
    this.tools = const [],
  });
  final Widget child;
  final Display d;
  final String label;
  final bool illustrated;
  final List<Widget> tools;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final wide = illustrated && d.split;
    return Stack(
      fit: StackFit.expand,
      children: [
        const Light(0, dim: .72),
        if (wide)
          Positioned.fill(
            left: d.w * .43,
            child: ShaderMask(
              blendMode: BlendMode.dstIn,
              shaderCallback: (rect) => const LinearGradient(
                colors: [Colors.transparent, Colors.white],
                stops: [0, .7],
              ).createShader(rect),
              child: ClipRect(
                child: OverflowBox(
                  maxHeight: double.infinity,
                  child: Jacket(0, d.w * .62, height: d.w * .88, light: true),
                ),
              ),
            ),
          ),
        Padding(
          padding: EdgeInsets.fromLTRB(
            d.gutter,
            d.top + 8,
            d.gutter,
            d.bottom + 10,
          ),
          child: Column(
            children: [
              Row(
                children: [
                  if (d.couch)
                    action('Back', Icons.chevron_left, nav.back, tv: true)
                  else
                    circle('Back', Icons.chevron_left, nav.back, flat: true),
                  gap(d.couch ? 22 : 10),
                  if (!d.mobile) ...[Jacket(0, d.couch ? 42 : 26), gap(10)],
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(label, d.meta * 1.08, bold: true, lines: 1),
                        if (label == 'The River Gate')
                          text('Through Chapter 7', d.meta * .88, color: muted),
                      ],
                    ),
                  ),
                  ...tools,
                  if (d.couch)
                    action(
                      'Use phone',
                      Icons.smartphone,
                      () => nav.go(Destination.pairDevice),
                      tv: true,
                    ),
                ],
              ),
              Expanded(
                child: Align(
                  alignment: wide ? Alignment.centerLeft : Alignment.center,
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: wide
                          ? d.w * .47
                          : d.couch
                          ? 1240
                          : 780,
                    ),
                    child: SingleChildScrollView(
                      padding: EdgeInsets.symmetric(
                        vertical: d.couch ? 36 : 16,
                      ),
                      child: child,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
