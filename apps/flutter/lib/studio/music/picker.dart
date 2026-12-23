import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/heading.dart';
import '../../reader/settings/phone_rows.dart';
import '../../reader/settings/phone_switch.dart';
import '../../reader/settings/route.dart';
import '../../ui/reader_segments.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import 'album.dart';
import 'art.dart';
import 'chapters.dart';
import 'mark.dart';
import 'rows.dart';
import 'sample.dart';

Future<void> openMusic(
  BuildContext context,
  MusicState state, {
  String query = '',
}) => showReaderSheet<void>(
  context: context,
  backgroundColor: Colors.transparent,
  constraints: const BoxConstraints(),
  timing: SheetMotion.form,
  builder: (sheet) => settingsBounds(
    Navigator(
      onGenerateRoute: (_) => SettingsDetail<void>(
        sheet: false,
        reduced: true,
        builder: (_) =>
            MusicPicker(state, query: query, close: () => Navigator.pop(sheet)),
      ),
    ),
  ),
);

enum _Shelf { albums, playlists, tracks }

class MusicPicker extends StatefulWidget {
  const MusicPicker(
    this.state, {
    this.query = '',
    this.chosen,
    this.purpose,
    this.close,
    super.key,
  });
  final VoidCallback? close;
  final MusicState state;
  final String query;
  final String? purpose;
  final ValueChanged<Music>? chosen;

  @override
  State<MusicPicker> createState() => _MusicPickerState();
}

class _MusicPickerState extends State<MusicPicker> {
  late final search = TextEditingController(text: widget.query)
    ..addListener(() => setState(() {}));
  final focus = FocusNode();
  _Shelf shelf = _Shelf.albums;

  String get wanted => search.text.trim().toLowerCase();

  @override
  void dispose() {
    search.dispose();
    focus.dispose();
    super.dispose();
  }

  bool matches(String? words) => words?.toLowerCase().contains(wanted) ?? false;

  Future<void> open(Music music) => openInside<void>(
    context,
    AlbumPage(
      widget.state,
      music,
      purpose: widget.purpose ?? 'Use for this book',
      choose:
          widget.chosen ??
          (music) => widget.state.change(
            () => widget.state
              ..music = music
              ..on = true,
          ),
    ),
  );

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: preferenceBackground(context, sheet: true),
    body: ListenableBuilder(
      listenable: widget.state,
      builder: (context, _) => UnderHeading(
        SettingsHeading(
          widget.purpose == null ? 'Music' : 'Choose music',
          leading: widget.close == null ? null : const SizedBox(width: 44),
          actions: [
            if (widget.close case final close?)
              GlassSurface(
                child: circle('Close', Icons.close_rounded, close, flat: true),
              ),
          ],
        ),
        widget.state.empty
            ? _Empty(choose: widget.state.owner ? widget.close : null)
            : CustomScrollView(
                physics: const BouncingScrollPhysics(
                  parent: AlwaysScrollableScrollPhysics(),
                ),
                slivers: [
                  const SliverToBoxAdapter(child: HeadingRoom()),
                  SliverPadding(
                    padding: EdgeInsets.fromLTRB(
                      20,
                      8,
                      20,
                      28 + MediaQuery.paddingOf(context).bottom,
                    ),
                    sliver: SliverToBoxAdapter(child: _contents(context)),
                  ),
                ],
              ),
      ),
    ),
  );

  Widget _contents(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (widget.state.music case final music?
          when widget.purpose == null && wanted.isEmpty) ...[
        _Current(widget.state, music, open: () => open(music)),
      ],
      _SearchField(search, focus),
      if (wanted.isNotEmpty) ...[
        gap(18),
        ..._found(),
      ] else ...[
        gap(8),
        ReaderSegments<_Shelf>(
          values: const {
            _Shelf.albums: 'Albums',
            _Shelf.playlists: 'Playlists',
            _Shelf.tracks: 'Tracks',
          },
          selected: shelf,
          choose: (value) => setState(() => shelf = value),
        ),
        gap(14),
        switch (shelf) {
          _Shelf.albums => _Albums(
            widget.purpose == null ? widget.state.music : null,
            open,
          ),
          _Shelf.playlists => Column(
            children: [
              for (final list in playlists)
                MusicLine(
                  list.title,
                  detail: '${list.count} tracks',
                  leading: PlaylistCover(list.of, 52),
                  trailing: const Forward(),
                  divider: list != playlists.last,
                  onTap: () => open(list.of.first),
                ),
            ],
          ),
          _Shelf.tracks => Column(
            children: [
              for (final album in albums.take(4))
                for (final track in album.tracks.take(3))
                  _TrackLine(album, track, () => open(album)),
            ],
          ),
        },
      ],
    ],
  );

  List<Widget> _found() {
    final records = [
      for (final album in albums)
        if (matches(album.title) || matches(album.artist)) album,
    ];
    final tracks = [
      for (final album in albums)
        for (final track in album.tracks)
          if (matches(track.title)) (album, track),
    ];
    final lists = playlists.where((list) => matches(list.title));
    Widget heading(String words) => Padding(
      padding: const EdgeInsets.only(top: 6, bottom: 4),
      child: Semantics(
        header: true,
        child: text(words, 20, bold: true, tracking: -.4),
      ),
    );
    if (records.isEmpty && tracks.isEmpty && lists.isEmpty) {
      return [
        gap(48),
        text(
          'Nothing called “${search.text.trim()}”',
          17,
          color: muted,
          align: TextAlign.center,
        ),
      ];
    }
    return [
      if (records.isNotEmpty) ...[
        heading('Albums'),
        for (final album in records)
          MusicLine(
            album.title,
            detail: [?album.artist, ?album.year].join(' · '),
            leading: MusicCover(album, 52),
            trailing: const Forward(),
            divider: album != records.last,
            onTap: () => open(album),
          ),
        gap(18),
      ],
      if (tracks.isNotEmpty) ...[
        heading('Tracks'),
        for (final (album, track) in tracks)
          _TrackLine(
            album,
            track,
            () => open(album),
            divider: (album, track) != tracks.last,
          ),
        gap(18),
      ],
      if (lists.isNotEmpty) ...[
        heading('Playlists'),
        for (final list in lists)
          MusicLine(
            list.title,
            detail: '${list.count} tracks',
            leading: PlaylistCover(list.of, 52),
            trailing: const Forward(),
            divider: false,
            onTap: () => open(list.of.first),
          ),
      ],
    ];
  }
}

class _TrackLine extends StatelessWidget {
  const _TrackLine(this.album, this.track, this.open, {this.divider = true});
  final Music album;
  final Track track;
  final VoidCallback open;
  final bool divider;
  @override
  Widget build(BuildContext context) => MusicLine(
    track.title,
    detail: [?album.artist, album.title].join(' · '),
    leading: MusicCover(album, 52),
    trailing: text(clock(track.seconds), 14, color: muted),
    divider: divider,
    onTap: open,
  );
}

class _Current extends StatelessWidget {
  const _Current(this.state, this.music, {required this.open});
  final MusicState state;
  final Music music;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final changed = state.chapters.values
        .where((c) => c.choice != ChapterChoice.book)
        .length;
    return PhoneGroup([
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 20),
        child: MusicLine(
          music.title,
          detail: [?music.artist, if (!state.on) 'Off'].join(' · '),
          leading: MusicCover(music, 56),
          trailing: Semantics(
            label: 'Play music in this book',
            toggled: state.on,
            child: PhoneSwitch(
              state.on,
              (value) => state.change(() => state.on = value),
            ),
          ),
          strong: true,
          divider: false,
          onTap: open,
        ),
      ),
      PhoneRow(
        'Different music for some chapters',
        subtitle: changed == 0 ? null : '$changed chapters have their own',
        onTap: () => openInside<void>(context, ChaptersPage(state)),
      ),
    ], elevated: true);
  }
}

class _SearchField extends StatelessWidget {
  const _SearchField(this.controller, this.focus);
  final TextEditingController controller;
  final FocusNode focus;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    const round = OutlineInputBorder(
      borderSide: BorderSide.none,
      borderRadius: BorderRadius.all(Radius.circular(40)),
    );
    return TextField(
      controller: controller,
      focusNode: focus,
      autocorrect: false,
      textInputAction: TextInputAction.search,
      style: type(17, color: tones.ink, tracking: -.2, optical: true),
      decoration: InputDecoration(
        filled: true,
        fillColor: preferenceSurface(context, elevated: true),
        isDense: true,
        hintText: 'Search music',
        hintStyle: type(17, color: tones.secondary, tracking: -.2),
        hintMaxLines: 1,
        prefixIcon: WpGlyph(Icons.search, size: 21, color: tones.secondary),
        prefixIconConstraints: const BoxConstraints(
          minWidth: 48,
          minHeight: 48,
        ),
        suffixIcon: controller.text.isEmpty
            ? null
            : circle(
                'Clear search',
                Icons.cancel,
                controller.clear,
                flat: true,
                tint: tones.secondary,
              ),
        contentPadding: const EdgeInsets.symmetric(vertical: 14),
        border: round,
        enabledBorder: round,
        focusedBorder: round,
      ),
    );
  }
}

class _Albums extends StatelessWidget {
  const _Albums(this.current, this.open);
  final Music? current;
  final ValueChanged<Music> open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      const between = 16.0;
      final side = (box.maxWidth - between) / 2;
      return Wrap(
        spacing: between,
        runSpacing: 20,
        children: [
          for (final album in albums)
            SizedBox(
              width: side,
              child: Press(
                [
                  album.title,
                  ?album.artist,
                  if (album == current) 'In this book',
                ].join(', '),
                () => open(album),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    MusicCover(album, side),
                    gap(8),
                    Row(
                      children: [
                        Flexible(
                          child: text(
                            album.title,
                            16,
                            lines: 2,
                            weight: FontWeight.w500,
                            tracking: -.2,
                          ),
                        ),
                        if (album == current) ...[
                          gap(5),
                          WpGlyph(
                            Icons.check,
                            size: 16,
                            color: Tones.of(context).accent,
                          ),
                        ],
                      ],
                    ),
                    if (album.artist case final artist?)
                      text(artist, 14, lines: 2, color: muted, tracking: -.1),
                  ],
                ),
                grow: false,
                radius: 14,
              ),
            ),
        ],
      );
    },
  );
}

class _Empty extends StatelessWidget {
  const _Empty({this.choose});
  final VoidCallback? choose;

  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(36, 90, 36, 120),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          MarkGlyph(Mark.note, size: 52, color: Tones.of(context).secondary),
          gap(18),
          text(
            'No music yet',
            24,
            weight: FontWeight.w700,
            tracking: -.5,
            align: TextAlign.center,
          ),
          gap(8),
          text(
            choose != null
                ? 'Choose the folders on your server that hold your music.'
                : 'Ask the person who runs your server to add some.',
            16,
            color: muted,
            height: 1.35,
            align: TextAlign.center,
          ),
          if (choose case final choose?) ...[
            gap(26),
            action(
              'Choose folders',
              null,
              choose,
              primary: true,
              prominent: true,
              size: 50,
            ),
          ],
        ],
      ),
    ),
  );
}
