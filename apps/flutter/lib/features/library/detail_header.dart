import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'covers.dart';
import 'edition.dart';

class DetailHeader extends StatelessWidget {
  const DetailHeader(this.d, this.e, this.read, this.discover, {super.key});
  final Display d;
  final Edition e;
  final VoidCallback read, discover;
  @override
  Widget build(BuildContext context) {
    final wide = d.wide || d.short;
    final h =
        d.h *
        (d.short
            ? .4
            : wide
            ? .415
            : d.split
            ? .375
            : .322);
    final w = e.audio ? h : h * (e.id == 0 ? .71 : .68);
    final top =
        d.top +
        (d.couch
            ? 34
            : d.short
            ? 18
            : wide
            ? 47
            : 64);
    final cover = Hero(
      tag: e.audio ? 'recording-${e.id}' : e.id,
      child: e.audio ? Album(e.id, w) : Jacket(e.id, w),
    );
    final title = _Lockup(d, e);
    final by = _Byline(d, e);
    final buttons = _Actions(d, e, read, discover);
    final summary = Padding(
      padding: EdgeInsets.only(
        top: d.short ? 10 : 17,
        bottom: d.short ? 10 : 20,
      ),
      child: text(
        e.summary,
        d.couch
            ? 28
            : d.split
            ? 19
            : 17,
        height: 1.38,
        lines: wide ? 3 : null,
      ),
    );
    if (!wide) {
      return Column(
        children: [
          gap(top),
          cover,
          gap(22),
          title,
          by,
          if (e.current != null) text(e.partLabel, d.meta, color: muted),
          gap(18),
          buttons,
          summary,
        ],
      );
    }
    final y =
        d.h *
        (d.couch
            ? .415
            : d.short
            ? .33
            : d.h <= 650
            ? .32
            : .41);
    return Stack(
      alignment: Alignment.topCenter,
      children: [
        Padding(
          padding: EdgeInsets.only(top: top),
          child: cover,
        ),
        Padding(
          padding: EdgeInsets.only(top: y),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              SizedBox(
                width: d.w * .47,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(width: (d.w - w) / 2 - d.inset - 16, child: title),
                    summary,
                    buttons,
                  ],
                ),
              ),
              const Spacer(),
              Flexible(
                flex: 8,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    by,
                    if (e.known.isNotEmpty)
                      Press(
                        'Characters',
                        () => context.read<AppNavigation>().go(
                          Destination.scenePeople,
                        ),
                        text(
                          'Featuring Mara, Jory, Elin  ›',
                          d.meta,
                          color: muted,
                          lines: 1,
                        ),
                      ),
                    gap(12),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _Lockup extends StatelessWidget {
  const _Lockup(this.d, this.e);
  final Display d;
  final Edition e;
  @override
  Widget build(BuildContext context) {
    final series = e.audio ? null : e.book.series;
    final heading = d.couch
        ? 89.0
        : d.short
        ? 33.0
        : d.wide
        ? d.w * .046
        : d.split
        ? 61.0
        : 40.0;
    return Column(
      crossAxisAlignment: d.wide || d.short
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        if (series != null) ...[
          Press(
            'View $series',
            () =>
                context.read<AppNavigation>().go(Destination.series, id: e.id),
            FittedBox(
              fit: BoxFit.scaleDown,
              child: text(
                '${series.toUpperCase()}   ·   BOOK ${e.book.volume}',
                d.couch
                    ? 23
                    : d.split
                    ? 15
                    : 12,
                tracking: d.couch ? 3.2 : 1.6,
                bold: true,
              ),
            ),
            radius: 6,
          ),
          gap(5),
        ],
        FittedBox(
          fit: BoxFit.scaleDown,
          child: text(
            e.name,
            heading,
            book: true,
            weight: FontWeight.w500,
            tracking: -heading * .025,
            height: 1.07,
          ),
        ),
        gap(d.couch ? 11 : 6),
        text(
          e.facts,
          d.couch
              ? 30
              : d.mobile
              ? 14
              : d.split
              ? 18
              : 16,
          height: 1.32,
          lines: 1,
        ),
      ],
    );
  }
}

class _Byline extends StatelessWidget {
  const _Byline(this.d, this.e);
  final Display d;
  final Edition e;
  @override
  Widget build(BuildContext context) {
    final label = Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: text(
        e.audio ? e.credit : 'By ${e.credit}  ›',
        d.meta,
        color: muted,
        lines: 1,
      ),
    );
    return e.audio
        ? label
        : Press(
            'About ${e.credit}',
            () =>
                context.read<AppNavigation>().go(Destination.author, id: e.id),
            label,
          );
  }
}

class _Actions extends StatelessWidget {
  const _Actions(this.d, this.e, this.read, this.discover);
  final Display d;
  final Edition e;
  final VoidCallback read, discover;
  @override
  Widget build(BuildContext context) {
    final h = d.couch
        ? 76.0
        : d.split
        ? 56.0
        : 48.0;
    final nav = context.read<AppNavigation>();
    return FittedBox(
      fit: BoxFit.scaleDown,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Press(
            e.primary,
            read,
            Container(
              padding: EdgeInsets.symmetric(horizontal: d.couch ? 28 : 15),
              height: h,
              decoration: pane(fill: white),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  WpGlyph(
                    e.audio
                        ? Icons.play_arrow_outlined
                        : Icons.menu_book_outlined,
                    size: d.couch ? 30 : 22,
                    color: base,
                  ),
                  if (d.w >= 600 || e.left == null) ...[
                    gap(8),
                    text(e.primary, d.meta, bold: true, color: base),
                  ],
                  if (e.left case final int left) ...[
                    gap(9),
                    SizedBox(
                      width: d.couch
                          ? 76
                          : d.w < 500
                          ? 32
                          : 48,
                      child: LinearProgressIndicator(
                        value: nav.data.reading.progress(e.id) / 100,
                        color: base,
                        backgroundColor: Colors.black26,
                        minHeight: 5,
                        borderRadius: BorderRadius.circular(8),
                      ),
                    ),
                    gap(9),
                    text(
                      '${durationLabel(left)} left',
                      d.meta * .91,
                      color: base,
                    ),
                  ],
                  if (e.audio) ...[
                    gap(8),
                    text(e.length(e.episode), d.meta, color: base),
                  ],
                ],
              ),
            ),
            first: d.couch,
          ),
          if (!e.audio) ...[
            gap(10),
            circle(
              'Listen to a sample',
              Icons.headphones_outlined,
              () => nav.go(Destination.listen, id: e.id),
              size: h,
            ),
            gap(10),
            action(
              'Discover',
              Icons.auto_awesome_outlined,
              discover,
              size: h,
              tv: d.couch,
            ),
          ],
        ],
      ),
    );
  }
}
