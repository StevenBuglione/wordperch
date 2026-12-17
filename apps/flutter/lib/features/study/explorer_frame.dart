part of 'explorer.dart';

/// The header stays in place as the character, evidence or result list scrolls.
class _ExplorerFrame extends StatelessWidget {
  const _ExplorerFrame(
    this.d,
    this.content, {
    this.browsing = false,
    this.split = false,
  });
  final Display d;
  final Widget content;
  final bool browsing, split;

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final button = d.couch ? 62.0 : 44.0;
    final spacing = d.mobile ? 9.0 : 18.0;
    void close() {
      while (nav.canPop && explorerRoutes.contains(nav.current.target)) {
        nav.back();
      }
    }

    return Stack(
      fit: StackFit.expand,
      children: [
        const Light(0, dim: .35),
        Padding(
          padding: EdgeInsets.fromLTRB(
            d.margin + d.side,
            d.top,
            d.margin + d.side,
            d.bottom,
          ),
          child: Column(
            children: [
              Padding(
                padding: EdgeInsets.symmetric(vertical: d.short ? 4 : 10),
                child: Row(
                  children: [
                    circle('Back', Icons.chevron_left, nav.back, size: button),
                    gap(spacing),
                    Expanded(
                      child: text(
                        browsing ? 'Library' : 'Book explorer',
                        d.caption + 2,
                        bold: true,
                        lines: 1,
                      ),
                    ),
                    if (!browsing) ...[
                      circle(
                        'Browse all',
                        Icons.people_outline,
                        () => nav.go(Destination.sceneExplore, id: 0),
                        size: button,
                      ),
                      gap(spacing),
                    ],
                    circle('Close explorer', Icons.close, close, size: button),
                  ],
                ),
              ),
              Expanded(
                child: split
                    ? content
                    : Center(
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: browsing
                                ? d.contentWidth
                                : d.couch
                                ? 1140
                                : 700,
                          ),
                          child: SingleChildScrollView(
                            padding: EdgeInsets.symmetric(
                              vertical: d.space * .5,
                            ),
                            child: SizedBox(
                              width: double.infinity,
                              child: content,
                            ),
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

class _Biography extends StatelessWidget {
  const _Biography(this.d, this.i, this.chapter);
  final Display d;
  final int i, chapter;

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final person = people[i];
    final events = [if (i != 1) 0, if (i == 1) 1, if (chapter >= 7) 2];
    return _ExplorerFrame(
      d,
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              PersonBadge(
                StoryMark.from(person.mark),
                d.couch
                    ? 142
                    : d.split
                    ? 94
                    : 68,
              ),
              gap(d.space),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      person.role,
                      d.caption,
                      color: gold,
                      weight: FontWeight.w500,
                    ),
                    gap(d.space * .23),
                    text(
                      person.name,
                      d.headline * 1.49,
                      book: true,
                      height: 1.08,
                    ),
                  ],
                ),
              ),
            ],
          ),
          gap(8),
          text(
            'AI biography   ·   Through Chapter $chapter',
            d.caption,
            color: muted,
          ),
          gap(d.space * .75),
          text(
            chapter >= 7 ? lives[i] : moments[events.first].detail,
            d.copy * 1.08,
            height: 1.48,
          ),
          gap(d.space),
          Wrap(
            spacing: d.space * .5,
            runSpacing: 8,
            children: [
              action(
                'Relationships',
                Icons.people_outline,
                () => nav.go(Destination.sceneBond, id: i),
                tv: d.couch,
                primary: true,
                first: d.couch,
              ),
              if (chapter >= 7)
                action(
                  'Ask',
                  Icons.auto_awesome_outlined,
                  () => nav.go(Destination.sceneInquiry, id: i),
                  tv: d.couch,
                ),
            ],
          ),
          gap(d.space),
          text('Timeline', d.caption, color: gold, weight: FontWeight.w500),
          for (final event in events)
            Press(
              moments[event].title,
              () => nav.go(Destination.scenePassage, id: event),
              Padding(
                padding: EdgeInsets.symmetric(vertical: d.space * .47),
                child: Row(
                  children: [
                    text(
                      'Ch. ${moments[event].chapter}',
                      d.caption,
                      color: gold,
                    ),
                    gap(d.space * .62),
                    Expanded(child: text(moments[event].title, d.copy)),
                    WpGlyph(Icons.menu_book, size: d.caption + 2, color: muted),
                  ],
                ),
              ),
              grow: false,
              radius: 20,
            ),
          if (chapter >= 7) ...[
            gap(d.space * .5),
            text(
              'Explore further',
              d.caption,
              color: gold,
              weight: FontWeight.w500,
            ),
            for (final q in [i, i + 3]) ...[gap(d.space * .34), _Inquiry(d, q)],
            for (final entry in [i == 1 ? 0 : 1, 2]) ...[
              gap(d.space * .34),
              ToolRow(
                d,
                entries[entry].$1,
                () => nav.go(Destination.sceneEntry, id: entry),
                icon: Icons.menu_book,
              ),
            ],
            gap(d.space * .5),
            action(
              'Brainstorm together',
              Icons.auto_awesome_outlined,
              () {
                final session = Discovery(
                  Destination.ideas,
                  books.first,
                  excerpts[chapter - 1],
                );
                final next = i == 0
                    ? session
                    : session.child(
                        Destination.kinship,
                        question: i == 1
                            ? 'Why did she trust Jory?'
                            : 'Who is her mother?',
                      );
                nav.go(next.page, idea: next);
              },
              flat: true,
              tint: gold,
              tv: d.couch,
            ),
          ],
        ],
      ),
    );
  }
}
