import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../books.dart';
import '../../catalog/samples.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'covers.dart';
import 'library_page.dart';
import 'reading_list.dart';
import 'rail.dart';

class Home extends StatefulWidget {
  const Home(this.d, {super.key, this.mix = false});
  final Display d;
  final bool mix;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  final controller = ScrollController();
  late final nav = context.read<AppNavigation>();
  late final reset = nav.resets[Branch.home]!;
  @override
  void initState() {
    super.initState();
    reset.addListener(top);
  }

  void top() {
    if (!controller.hasClients) return;
    if (MediaQuery.disableAnimationsOf(context)) {
      controller.jumpTo(0);
    } else {
      controller.animateTo(
        0,
        duration: const Duration(milliseconds: 290),
        curve: curve,
      );
    }
  }

  @override
  void dispose() {
    reset.removeListener(top);
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final model = context
        .select<ReadingList, ({int? last, int chapter, int revision})>(
          (m) => (
            last: m.lastRead,
            chapter: m.at(m.lastRead ?? 0).chapter,
            revision: m.revision,
          ),
        );
    final id = model.last;
    if (id == null && !widget.mix) return LibraryPage(d, fresh: true);
    return ListView(
      controller: controller,
      padding: EdgeInsets.only(bottom: d.mobile ? 20 : d.footer + 36),
      children: [
        if (widget.mix)
          gap(d.header + 18)
        else
          _CoverHero(d, id!, model.chapter),
        if (d.short) gap(24),
        _Shelves(d, widget.mix),
      ],
    );
  }
}

class _CoverHero extends StatelessWidget {
  const _CoverHero(this.d, this.id, this.chapter);
  final Display d;
  final int id, chapter;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final tv = d.couch, tiny = d.h <= 640;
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
    final caption = id == 0
        ? 'Chapter ${chapter + 1}  ·  ${chapters[chapter]}'
        : '${books[id].author}  ·  Chapter ${chapter + 1}';
    void details() => nav.go(Destination.detail, id: id);
    return Stack(
      alignment: Alignment.topCenter,
      children: [
        Positioned.fill(child: Light(id)),
        Column(
          children: [
            gap(d.header + space),
            Press(
              'Open ${books[id].title}',
              details,
              Hero(tag: id, child: Jacket(id, width)),
              radius: 10,
            ),
            gap(space),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14),
              child: text(
                books[id].title,
                tv
                    ? 64
                    : tiny
                    ? 29
                    : d.split
                    ? 45
                    : 34,
                book: true,
                tracking: -.6,
                height: 1.09,
                lines: 1,
              ),
            ),
            if (!d.short) ...[
              gap(space * .42),
              text(caption, tv ? 27 : d.meta, color: muted),
            ],
            gap(space),
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                action(
                  'Resume',
                  Icons.menu_book_rounded,
                  () => nav.go(Destination.focus, id: id),
                  primary: true,
                  first: tv,
                  tv: tv,
                ),
                gap(tv ? 26 : 12),
                action('Details', Icons.info_outline, details, tv: tv),
              ],
            ),
            gap(space),
          ],
        ),
      ],
    );
  }
}

const collections = {
  'Into the night': [5, 6, 0],
  'By the water': [0, 3, 1],
  'Far from home': [1, 4, 2],
};

class _Shelves extends StatelessWidget {
  const _Shelves(this.d, this.mix);
  final Display d;
  final bool mix;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final read = nav.data.reading;
    final prefs = context.watch<ShelfPreferences>();
    final unread = recentBooks.where(
      (i) => !read.started(i) && !read.finished(i),
    );
    final saved = unread.where(prefs.saved.contains).toList();
    final recent = unread.where((id) => !prefs.saved.contains(id)).toList();
    final themed = [5, 6, 4, 2, 0, 1, 3].where(recent.contains).toList();
    final variant = prefs.themed && themed.isNotEmpty;
    return Column(
      children: [
        if (mix)
          _PrintShelf(d, 'Your books', recentBooks, hero: false)
        else ...[
          _PrintShelf(d, 'Continue Reading', read.alsoReading),
          if (d.mobile) gap(27),
          _PrintShelf(
            d,
            variant ? 'Worlds after dark' : 'Recently added',
            variant ? themed : recent,
            more: 'See all',
            run: () => nav.select(Branch.library),
          ),
          _PrintShelf(d, 'Saved', saved),
        ],
        if (mix || prefs.audio) ...[
          if (prefs.group != 2) _AudioShelf(d, 0),
          if (prefs.group != 1) _AudioShelf(d, 3),
        ],
        if (mix || prefs.collections)
          for (final c in collections.entries)
            _PrintShelf(
              d,
              c.key,
              c.value,
              hero: false,
              more: 'Open collection',
              run: () => nav.go(Destination.collection, key: c.key),
            ),
        gap(20),
        action(
          'Edit Home',
          Icons.tune,
          () => editHome(context),
          flat: true,
          tv: d.couch,
        ),
      ],
    );
  }
}

class _PrintShelf extends StatelessWidget {
  const _PrintShelf(
    this.d,
    this.label,
    this.ids, {
    this.more,
    this.run,
    this.hero = true,
  });
  final Display d;
  final String label;
  final List<int> ids;
  final String? more;
  final VoidCallback? run;
  final bool hero;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    return Rail(
      d,
      label,
      ids.length,
      (index, w) {
        final id = ids[index];
        return Press(
          'Open ${books[id].title}',
          () => nav.go(Destination.detail, id: id),
          Center(
            child: hero ? Hero(tag: id, child: Jacket(id, w)) : Jacket(id, w),
          ),
          radius: 10,
        );
      },
      shelf: true,
      size: d.printedWidth,
      more: more,
      open: run,
    );
  }
}

class _AudioShelf extends StatelessWidget {
  const _AudioShelf(this.d, this.offset);
  final Display d;
  final int offset;
  @override
  Widget build(BuildContext context) {
    final size = d.couch
        ? 222.0
        : d.wide
        ? ((d.w - 342) / 6).clamp(1.0, 218.0).floorToDouble()
        : !d.mobile
        ? 166.0
        : 142.0;
    return Rail(
      d,
      offset == 0 ? 'Audiobooks' : 'New podcast episodes',
      3,
      (i, w) {
        final hit = context.read<AppNavigation>().data.catalog.album(
          i + offset,
        );
        final line = recordings[hit.id].byline;
        return Press(
          hit.title,
          () => openHit(context, hit),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Hero(tag: 'recording-${hit.id}', child: Album(hit.id, w)),
              gap(d.shelfGap * .5),
              text(
                hit.title,
                d.couch
                    ? 30
                    : d.split
                    ? 18
                    : 17,
                lines: 1,
              ),
              text(
                d.couch
                    ? line.replaceFirst('Read by ', '').split('·').last.trim()
                    : line,
                d.couch
                    ? 25
                    : d.split
                    ? 16
                    : 14,
                lines: 2,
                color: muted,
              ),
            ],
          ),
          radius: 16,
        );
      },
      size: size,
      shelf: true,
      audio: true,
      height:
          size +
          d.shelfGap * .5 +
          MediaQuery.textScalerOf(context).scale(
            d.couch
                ? 106
                : d.split
                ? 65
                : 59,
          ),
    );
  }
}

class ShelfPreferences extends ChangeNotifier {
  bool audio = false, collections = false, themed = false;
  int group = 0;
  final saved = <int>{};
  final lists = <String>{};
  void toggle(int id) {
    if (!saved.remove(id)) saved.add(id);
    notifyListeners();
  }

  void update(void Function() change) {
    change();
    notifyListeners();
  }
}

void editHome(BuildContext context) =>
    context.read<AppNavigation>().go(Destination.personalize);
