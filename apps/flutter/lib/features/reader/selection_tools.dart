part of 'reading_tools.dart';

class _Selection extends StatelessWidget {
  const _Selection(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>(),
        s = nav.data,
        p = context.watch<ReaderPreferences>();
    final mark = p.mark(s.book, s.chapter);
    final sample = s.book == 0 && s.chapter == 6;
    final line = sample ? passage : s.text;
    return ToolPage(
      d,
      'Chapter ${s.chapter + 1}',
      'A passage',
      'Selected · ${s.current.title}',
      book: s.book,
      icon: Icons.format_quote,
      controls: [
        SelectableText(line, style: type(d.meta * 1.25, book: true)),
        Wrap(
          spacing: 12,
          children: [
            for (final (i, hue) in hues.indexed)
              Press(
                colorNames[i + 1],
                () => p.highlight(s.book, s.chapter, mark == i ? null : i),
                CircleAvatar(
                  backgroundColor: hue,
                  radius: d.couch ? 34 : 23,
                  child: i == mark
                      ? const WpGlyph(Icons.check, color: base)
                      : null,
                ),
              ),
          ],
        ),
        ToolRow(
          d,
          'Explain',
          () {
            s.contextBook = s.book;
            s.prompt = 'Explain this passage';
            s.answer = sample
                ? 'The tide lines measure the time Mara has left before the gate closes.'
                : s.current.summary;
            nav.go(Destination.sceneExplain);
          },
          icon: Icons.auto_awesome_outlined,
          first: true,
        ),
        ToolRow(
          d,
          'Brainstorm',
          () => nav.go(sample ? Destination.ideas : Destination.anchorIdea),
          icon: Icons.hub_outlined,
        ),
        ToolRow(
          d,
          'Add note',
          () {
            s.contextBook = s.book;
            s.create('Chapter ${s.chapter + 1}', '“$line”\n\n');
            nav.open(Scene.blank);
          },
          subtitle: 'Keep the quote with your thought',
          icon: Icons.edit_note,
        ),
        if (sample) ...[
          ToolRow(
            d,
            'Tide',
            () => nav.go(Destination.word),
            icon: Icons.spellcheck,
          ),
          ToolRow(
            d,
            'Translate',
            () => nav.go(Destination.translate),
            icon: Icons.translate,
          ),
          ToolRow(
            d,
            'Explore the harbour map',
            () => nav.go(Destination.figure),
            icon: Icons.map_outlined,
          ),
        ],
        ToolRow(
          d,
          'X-Ray',
          () => nav.go(Destination.xray),
          icon: Icons.people_outline,
        ),
      ],
    );
  }
}

class _XRay extends StatelessWidget {
  const _XRay(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final n = context.read<AppNavigation>(), s = n.data;
    return ToolPage(
      d,
      'X-Ray',
      s.book == 0 ? chapters[s.chapter] : s.current.title,
      'Through Chapter ${s.chapter + 1}',
      book: s.book,
      lead: Text(
        s.text.split(' ').take(7).join(' '),
        style: type(d.meta, book: true),
      ),
      controls: [
        if (s.book == 0 && s.chapter >= 1) ...[
          text('People', d.meta, bold: true, color: gold),
          for (final (i, person) in people.indexed)
            if (i != 1 || s.chapter >= 5)
              ToolRow(
                d,
                person.name,
                () => n.go(Destination.sceneBio, id: i),
                icon: [
                  Icons.explore_outlined,
                  Icons.account_balance_outlined,
                  Icons.map_outlined,
                ][i],
                subtitle: person.role,
                first: i == 0,
              ),
          ToolRow(
            d,
            'How they’re connected',
            () => n.go(Destination.sceneBond, id: s.chapter >= 5 ? 0 : 2),
            icon: Icons.people_outline,
          ),
          text('Places & objects', d.meta, bold: true, color: gold),
          ToolRow(
            d,
            'The harbour map',
            () => n.go(Destination.figure),
            subtitle: 'A map that tells time',
            icon: Icons.map_outlined,
          ),
          if (s.chapter >= 6)
            ToolRow(
              d,
              'The gate key',
              () => n.go(Destination.mentions),
              subtitle: 'A promise kept',
              icon: Icons.lock_outline,
            ),
        ] else ...[
          text('No character entries in this sample yet.', d.meta),
          action(
            'Return to reading',
            Icons.menu_book,
            n.back,
            tv: d.couch,
            primary: true,
          ),
        ],
      ],
    );
  }
}

class _Word extends StatelessWidget {
  const _Word(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final p = context.watch<ReaderPreferences>(),
        n = context.read<AppNavigation>();
    return ToolPage(
      d,
      'Dictionary',
      'tide',
      '/taɪd/   ·   noun',
      icon: Icons.spellcheck,
      controls: [
        text('The regular rise and fall of the sea.', d.meta * 1.3, book: true),
        text(passage, d.meta),
        ToolRow(
          d,
          p.wordSaved ? 'In vocabulary' : 'Save word',
          () => p.change(() => p.wordSaved = !p.wordSaved),
          checked: p.wordSaved,
          first: true,
        ),
        ToolRow(
          d,
          'Tide in this book',
          () => n.go(Destination.mentions),
          icon: Icons.search,
        ),
      ],
    );
  }
}

class _Translation extends StatelessWidget {
  const _Translation(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final p = context.watch<ReaderPreferences>(),
        n = context.read<AppNavigation>();
    return ToolPage(
      d,
      'Translate',
      'In context',
      'Only the selected sentence · Sample translation',
      icon: Icons.translate,
      controls: [
        text('English · Chapter 7', d.meta, color: gold),
        text(passage, d.meta, book: true),
        ToolRow(
          d,
          p.language == 0 ? 'Spanish' : 'French',
          () => p.change(() => p.language = 1 - p.language),
          subtitle: 'Change language',
          first: true,
          icon: Icons.translate,
        ),
        text(
          p.language == 0
              ? 'Mara siguió con el dedo las líneas de la marea en el mapa, contando las horas como le había enseñado su madre.'
              : 'Mara suivit du doigt les lignes de marée sur la carte, comptant les heures comme sa mère le lui avait appris.',
          d.meta * 1.24,
          book: true,
        ),
        ToolRow(
          d,
          'Original word · Tide',
          () => n.go(Destination.word),
          icon: Icons.menu_book,
        ),
        ToolRow(
          d,
          'Keep translation',
          () => p.change(() => p.keepTranslation = !p.keepTranslation),
          checked: p.keepTranslation,
        ),
      ],
    );
  }
}
