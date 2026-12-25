import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/wp_glyph.dart';
import '../../library_session.dart';
import '../parts.dart';
import 'lit.dart';

abstract final class CouchSize {
  static const hero = 72.0;
  static const page = 64.0;
  static const heading = 31.0;
  static const name = 31.0;
  static const body = 29.0;
  static const title = 26.0;
  static const note = 24.0;
  static const edge = 80.0;
  static const between = 62.0;
  static const cover = Size(260, 390);
  static const space = 40.0;

  static double lines(BuildContext context, double size, int count) =>
      MediaQuery.textScalerOf(context).scale(size) * 1.26 * count;
}

class CouchHeading extends StatelessWidget {
  const CouchHeading(
    this.title, {
    this.why,
    this.edge = CouchSize.edge,
    this.under = 24,
    super.key,
  });
  final String title;
  final String? why;
  final double edge, under;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.fromLTRB(edge, 0, edge, under),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(header: true, child: _line(context)),
        if (why case final line?)
          text(line, CouchSize.note, color: quiet(context), lines: 1),
      ],
    ),
  );

  Widget _line(BuildContext context) {
    final ink = Tones.of(context).ink;
    Widget said(bool lit) => TweenAnimationBuilder<double>(
      tween: Tween(end: lit ? 1 : .62),
      duration: motion(context, 180),
      builder: (_, strength, _) => text(
        title,
        CouchSize.heading,
        weight: FontWeight.w700,
        tracking: -.4,
        height: 1.2,
        color: ink.withValues(alpha: strength),
        lines: 1,
      ),
    );
    final lit = CouchBand.of(context)?.lit;
    return lit == null
        ? said(true)
        : ValueListenableBuilder(
            valueListenable: lit,
            builder: (_, on, _) => said(on),
          );
  }
}

class CouchScroll extends StatelessWidget {
  const CouchScroll(this.slivers, {this.controller, this.memory, super.key});
  final List<Widget> slivers;
  final ScrollController? controller;
  final Object? memory;

  @override
  Widget build(BuildContext context) => CouchBands(
    child: CustomScrollView(
      key: memory == null ? null : PageStorageKey(memory!),
      controller: controller,
      clipBehavior: Clip.none,
      physics: const ClampingScrollPhysics(),
      scrollCacheExtent: const ScrollCacheExtent.pixels(900),
      slivers: [
        ...slivers,
        SliverToBoxAdapter(
          child: SizedBox(height: MediaQuery.paddingOf(context).bottom + 22),
        ),
      ],
    ),
  );
}

class CouchPage extends StatelessWidget {
  const CouchPage(this.session, this.light, this.child, {super.key});
  final LibrarySession session;
  final CatalogBook? light;
  final Widget child;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Tones.of(context).canvas,
    body: Stack(
      fit: StackFit.expand,
      children: [BookSky(session, light), child],
    ),
  );
}

class CouchTop extends StatelessWidget {
  const CouchTop(this.title, {this.note, this.more, this.trailing, super.key});
  final String title;
  final String? note, more;
  final Widget? trailing;

  static Widget sliver(
    BuildContext context,
    String title, {
    String? note,
    String? more,
    Widget? trailing,
  }) => SliverToBoxAdapter(
    child: Padding(
      padding: EdgeInsets.only(top: MediaQuery.paddingOf(context).top + 24),
      child: CouchTop(title, note: note, more: more, trailing: trailing),
    ),
  );

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(CouchSize.edge, 0, CouchSize.edge, 36),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 32,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Semantics(
                header: true,
                child: text(
                  title,
                  CouchSize.page,
                  weight: FontWeight.w700,
                  tracking: -1.7,
                  height: 1.1,
                  lines: 2,
                ),
              ),
              if (note case final line?) ...[
                gap(6),
                text(line, CouchSize.body, color: quiet(context), lines: 2),
              ],
              if (more case final line?) ...[
                gap(12),
                text(line, CouchSize.title, lines: 3, height: 1.4),
              ],
            ],
          ),
        ),
        ?trailing,
      ],
    ),
  );
}

class CouchWaiting extends StatelessWidget {
  const CouchWaiting({super.key});

  @override
  Widget build(BuildContext context) => const Center(
    child: SizedBox.square(
      dimension: 56,
      child: CircularProgressIndicator(strokeWidth: 4),
    ),
  );
}

class CouchNote extends StatelessWidget {
  const CouchNote(this.line, {this.icon, super.key});
  final String line;
  final IconData? icon;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
    child: Row(
      spacing: 16,
      children: [
        if (icon case final mark?)
          WpGlyph(mark, size: 30, color: quiet(context)),
        Flexible(child: text(line, CouchSize.body, color: quiet(context))),
      ],
    ),
  );
}
