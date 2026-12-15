import 'package:flutter/material.dart';
import 'books.dart';
import 'kit.dart';
import 'presets.dart';

void browse(BuildContext c, Session data, Open open) {
  String query = '';
  sheet(
    c,
    'Library',
    StatefulBuilder(
      builder: (ctx, update) => Column(
        children: [
          TextField(
            onChanged: (s) => update(() => query = s.toLowerCase()),
            decoration: const InputDecoration(
              hintText: 'Search titles or authors',
              prefixIcon: Icon(Icons.search),
            ),
          ),
          gap(12),
          for (final (i, b) in books.indexed)
            if (('${b.title} ${b.author}').toLowerCase().contains(query))
              Press(
                b.title,
                () {
                  Navigator.pop(ctx);
                  data.choose(i);
                  open(Scene.details);
                },
                Padding(
                  padding: const EdgeInsets.all(8),
                  child: Row(
                    children: [
                      Jacket(i, 45),
                      gap(16),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(b.title, 22, book: true),
                            text(b.author, 16, color: muted),
                          ],
                        ),
                      ),
                      const Icon(Icons.chevron_right),
                    ],
                  ),
                ),
                radius: 12,
              ),
        ],
      ),
    ),
  );
}

class Home extends StatefulWidget {
  const Home(this.d, this.data, this.open, {super.key});
  final Display d;
  final Session data;
  final Open open;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  final rail = ScrollController();
  @override
  void dispose() {
    rail.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d, tv = d.couch, tiny = d.h <= 640;
    final width = tv
        ? 216.0
        : d.short
        ? 108.0
        : d.wide
        ? (d.h * .222).clamp(146.0, 255.0)
        : d.split
        ? 266.0
        : (d.w * .46).clamp(0.0, 192.0);
    final space = tv
        ? 14.0
        : d.short
        ? 4.0
        : d.wide
        ? 10.0
        : 13.0;
    final margin = tv
        ? 110.0
        : d.short
        ? 70.0
        : d.split
        ? 64.0
        : 20.0;
    final thumb = tv
        ? 182.0
        : d.wide
        ? 158.0
        : d.split
        ? 136.0
        : d.short
        ? 96.0
        : 108.0;
    void choose(int id, [Scene target = Scene.details]) {
      widget.data.choose(id);
      widget.open(target);
    }

    Widget cover(int id, double size) => Press(
      'Open ${books[id].title}',
      () => choose(id),
      Hero(tag: id, child: Jacket(id, size)),
      radius: 10,
    );
    void slide(int sign) => rail.animateTo(
      (rail.offset + sign * (thumb + 20) * 3).clamp(
        0.0,
        rail.position.maxScrollExtent,
      ),
      duration: Duration(
        milliseconds: MediaQuery.disableAnimationsOf(context) ? 1 : 330,
      ),
      curve: curve,
    );
    Widget shelf(String heading, List<int> ids, {bool recent = false}) =>
        Padding(
          padding: EdgeInsets.only(
            left: margin,
            right: margin,
            top: tv ? 18 : 8,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              between([
                text(
                  heading,
                  tv
                      ? 36
                      : d.wide
                      ? 27
                      : 21,
                  bold: true,
                ),
                if (recent)
                  Row(
                    children: [
                      action(
                        'See all',
                        null,
                        () => browse(context, widget.data, widget.open),
                        flat: true,
                        tint: gold,
                      ),
                      if (d.wide) ...[
                        circle(
                          'Previous covers',
                          Icons.chevron_left,
                          () => slide(-1),
                          size: 36,
                        ),
                        gap(8),
                        circle(
                          'More covers',
                          Icons.chevron_right,
                          () => slide(1),
                          size: 36,
                        ),
                      ],
                    ],
                  ),
              ]),
              SingleChildScrollView(
                controller: recent ? rail : null,
                scrollDirection: Axis.horizontal,
                padding: EdgeInsets.symmetric(
                  horizontal: 2,
                  vertical: tv ? 22 : 15,
                ),
                child: Row(
                  children: [
                    for (final id in ids) ...[
                      cover(id, thumb),
                      gap(d.split ? 20 : 12),
                    ],
                  ],
                ),
              ),
            ],
          ),
        );
    final reading = widget.data.reading;
    final active = reading.lastRead;
    return ListView(
      padding: EdgeInsets.only(bottom: d.mobile ? 20 : d.footer + 36),
      children: [
        if (active != null)
          Stack(
            alignment: Alignment.topCenter,
            children: [
              Positioned.fill(child: Light(active)),
              Column(
                children: [
                  gap(d.header + space),
                  cover(active, width),
                  gap(space),
                  text(
                    books[active].title,
                    tv
                        ? 64
                        : tiny
                        ? 29
                        : d.split
                        ? 45
                        : 34,
                    book: true,
                    height: 1.09,
                  ),
                  if (!d.short) ...[
                    gap(space * .42),
                    text(
                      active == 0
                          ? 'Chapter ${reading.at(active).chapter + 1}  ·  ${chapters[reading.at(active).chapter]}'
                          : books[active].author,
                      tv
                          ? 27
                          : d.split
                          ? 18
                          : 15,
                      color: muted,
                    ),
                  ],
                  gap(space),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      action(
                        'Resume',
                        Icons.menu_book_rounded,
                        () => choose(active, Scene.reader),
                        primary: true,
                        first: tv,
                        tv: tv,
                      ),
                      gap(tv ? 26 : 12),
                      action(
                        'Details',
                        Icons.info_outline,
                        () => choose(active),
                        tv: tv,
                      ),
                    ],
                  ),
                  gap(space),
                ],
              ),
            ],
          ),
        if (d.short) gap(24),
        if (reading.alsoReading.isNotEmpty)
          shelf('Continue Reading', reading.alsoReading),
        if (d.mobile) gap(27),
        shelf(
          'Recently added',
          widget.data.catalog.order
              .take(13)
              .where((i) => !reading.started(i) && !reading.finished(i))
              .toList(),
          recent: true,
        ),
      ],
    );
  }
}

class Details extends StatelessWidget {
  const Details(this.d, this.data, this.open, this.back, {super.key});
  final Display d;
  final Session data;
  final Open open;
  final VoidCallback back;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch, wide = d.wide || d.short, id = data.book, b = books[id];
    final h =
        d.h *
        (d.short
            ? 0.4
            : wide
            ? 0.415
            : d.split
            ? 0.375
            : .322);
    final size = h * (id == 0 ? 0.71 : .68);
    final top =
        d.top +
        (tv
            ? 34
            : d.short
            ? 18
            : wide
            ? 47
            : 64);
    final edge = d.inset;
    final meta = tv
        ? 27.0
        : d.short
        ? 15.0
        : d.split
        ? 18.0
        : 15.0;
    final poster = Hero(tag: id, child: Jacket(id, size));
    void read([int? i]) {
      data.choose(id, i);
      open(Scene.reader);
    }

    void discover() {
      data.contextBook = id;
      open(Scene.ask);
    }

    void credits() => sheet(
      context,
      b.author,
      Column(
        children: [
          for (final (i, item) in books.indexed)
            if (item.author == b.author)
              option(context, item.title, Icons.menu_book, () {
                data.choose(i);
                open(Scene.details);
              }, selected: i == id),
        ],
      ),
    );
    final lockup = Column(
      crossAxisAlignment: wide
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        if (!d.short && id < 2) ...[
          text(
            'T H E  H A R B O U R  N O V E L S     ·     B O O K  ${2 - id}',
            tv
                ? 20
                : d.split
                ? 12
                : 10,
            bold: true,
          ),
          gap(5),
        ],
        FittedBox(
          fit: BoxFit.scaleDown,
          child: text(
            b.title,
            tv
                ? 86
                : d.short
                ? 32
                : d.wide
                ? 65
                : d.split
                ? 52
                : 39,
            book: true,
            height: 1.04,
          ),
        ),
        gap(9),
        text('${b.genre}    ·    ${b.year}    ·    3h 12m', meta),
      ],
    );
    final blurb = Padding(
      padding: EdgeInsets.only(
        top: d.short ? 10 : 17,
        bottom: d.short ? 10 : 20,
      ),
      child: text(
        b.summary,
        tv
            ? 28
            : d.short
            ? 16
            : d.split
            ? 20
            : 17,
        height: 1.35,
      ),
    );
    final by = Press(
      'About ${b.author}',
      credits,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 10),
        child: text('By ${b.author}  ›', meta, color: muted),
      ),
    );
    final resume = Press(
      'Resume',
      () => read(),
      Container(
        padding: EdgeInsets.symmetric(horizontal: tv ? 28 : 15),
        height: tv
            ? 76
            : d.split
            ? 56
            : 48,
        decoration: pane(fill: white),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.menu_book_outlined, size: tv ? 30 : 22, color: base),
            if (d.w >= 600) ...[
              gap(8),
              text('Resume', meta, bold: true, color: base),
            ],
            gap(9),
            Container(
              width: tv
                  ? 76
                  : d.w < 500
                  ? 32
                  : 48,
              height: 5,
              decoration: pane(fill: base),
            ),
            gap(9),
            text('12 min left', meta * .91, color: base),
          ],
        ),
      ),
      first: tv,
    );
    final actions = FittedBox(
      fit: BoxFit.scaleDown,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          resume,
          gap(10),
          circle(
            'Listen to a sample',
            Icons.headphones_outlined,
            () => sheet(
              context,
              'Listening sample',
              Column(
                children: [
                  text(b.line, 22, book: true),
                  option(
                    context,
                    'Read in Focus',
                    Icons.play_arrow,
                    () => read(),
                  ),
                ],
              ),
            ),
            size: tv
                ? 76
                : d.split
                ? 56
                : 48,
          ),
          gap(10),
          action(
            'Discover',
            Icons.auto_awesome_outlined,
            discover,
            size: tv
                ? 76
                : d.split
                ? 56
                : 48,
            tv: tv,
          ),
        ],
      ),
    );
    final heading = tv
        ? 38.0
        : d.split
        ? 28.0
        : 23.0;
    final cardW = d.w < 500
        ? d.w * .62
        : (d.w -
                  2 * edge -
                  18 *
                      (d.wide
                          ? 3
                          : d.split
                          ? 2
                          : 1)) /
              (d.wide
                  ? 4
                  : d.split
                  ? 3
                  : 2);
    return Stack(
      children: [
        Positioned(
          top: 0,
          left: 0,
          right: 0,
          height: d.h * .88,
          child: Light(id),
        ),
        ListView(
          padding: EdgeInsets.fromLTRB(edge, 0, edge, d.bottom + 90),
          children: [
            if (wide)
              Stack(
                alignment: Alignment.topCenter,
                children: [
                  Padding(
                    padding: EdgeInsets.only(top: top),
                    child: poster,
                  ),
                  Padding(
                    padding: EdgeInsets.only(
                      top:
                          d.h *
                          (tv
                              ? 0.415
                              : d.short
                              ? 0.33
                              : d.h <= 650
                              ? 0.32
                              : .41),
                    ),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        SizedBox(
                          width: d.w * .47,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              SizedBox(
                                width: (d.w - size) / 2 - edge - 20,
                                child: lockup,
                              ),
                              blurb,
                              actions,
                            ],
                          ),
                        ),
                        const Spacer(),
                        Column(
                          crossAxisAlignment: CrossAxisAlignment.end,
                          children: [
                            by,
                            if (id == 0)
                              Press(
                                'Characters',
                                discover,
                                text(
                                  'Featuring Mara, Jory, Elin  ›',
                                  meta,
                                  color: muted,
                                ),
                              ),
                            gap(12),
                          ],
                        ),
                      ],
                    ),
                  ),
                ],
              )
            else
              Column(
                children: [
                  gap(top),
                  poster,
                  gap(22),
                  lockup,
                  by,
                  text(
                    'Chapter ${data.chapter + 1}   ·   ${chapters[data.chapter]}',
                    meta,
                    color: muted,
                  ),
                  gap(18),
                  actions,
                  blurb,
                ],
              ),
            gap(tv ? 55 : 32),
            Row(
              children: [
                text('Chapters  ›', heading, bold: true),
                if (wide && !d.short) ...[
                  gap(30),
                  text(
                    'Chapter ${data.chapter + 1}   ·   ${chapters[data.chapter]}',
                    meta,
                    color: muted,
                  ),
                ],
              ],
            ),
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              reverse: !d.wide,
              padding: const EdgeInsets.symmetric(vertical: 18),
              child: Row(
                children: [
                  for (int i = 0; i < chapters.length; i++) ...[
                    if (i > 0) gap(18),
                    Press(
                      chapters[i],
                      () => read(i),
                      Container(
                        width: cardW,
                        padding: EdgeInsets.all(tv ? 24 : 14),
                        decoration: pane(
                          radius: 12,
                          fill: const Color(0x12ffffff),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            between([
                              text(
                                'Chapter ${i + 1}',
                                meta * .82,
                                color: i == data.chapter ? gold : muted,
                              ),
                              Icon(
                                i == data.chapter
                                    ? Icons.bookmark_outline
                                    : Icons.check_circle_outline,
                                size: meta,
                                color: i == data.chapter ? gold : muted,
                              ),
                            ]),
                            gap(6),
                            text(chapters[i], meta * 1.22, book: true),
                            gap(8),
                            text(
                              [
                                '24 min',
                                '28 min',
                                '25 min',
                                '33 min',
                                '22 min',
                                '30 min  ·  1 note',
                                '12 min remaining  ·  1 note',
                              ][i],
                              meta * .78,
                              color: muted,
                            ),
                            if (i == data.chapter) ...[
                              gap(9),
                              const LinearProgressIndicator(
                                value: .6,
                                minHeight: 2,
                                color: gold,
                                backgroundColor: glass,
                              ),
                            ],
                          ],
                        ),
                      ),
                      radius: 12,
                    ),
                  ],
                ],
              ),
            ),
            gap(20),
            text('Characters & author', heading, bold: true),
            gap(18),
            Wrap(
              spacing: 12,
              runSpacing: 10,
              children: [
                if (id == 0)
                  for (final name in ['Mara', 'Jory', 'Elin'])
                    action(name, Icons.person_outline, discover, tv: tv),
                action(b.author, Icons.edit_outlined, credits, tv: tv),
              ],
            ),
          ],
        ),
        Positioned(
          top: d.top + 8,
          left: edge,
          right: edge,
          child: between([
            circle('Back', Icons.chevron_left, back, size: tv ? 68 : 44),
            Row(
              children: [
                circle('Add a note', Icons.add, () {
                  data.create(b.title, b.line);
                  open(Scene.blank);
                }, size: tv ? 68 : 44),
                gap(12),
                circle(
                  'More',
                  Icons.more_horiz,
                  () => browse(context, data, open),
                  size: tv ? 68 : 44,
                ),
              ],
            ),
          ]),
        ),
      ],
    );
  }
}
