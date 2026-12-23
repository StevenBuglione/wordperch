import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/heading.dart';
import '../../reader/settings/phone_rows.dart';
import '../../reader/settings/route.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';

typedef MusicFolder = ({String name, String detail, bool missing});

class MusicFoldersPage extends StatefulWidget {
  const MusicFoldersPage({this.empty = false, super.key});
  final bool empty;

  @override
  State<MusicFoldersPage> createState() => _MusicFoldersPageState();
}

class _MusicFoldersPageState extends State<MusicFoldersPage> {
  late final folders = <MusicFolder>[
    if (!widget.empty) ...[
      (name: 'Albums', detail: '1,284 tracks', missing: false),
      (name: 'Piano', detail: 'Reading 212 of 640 tracks', missing: false),
      (name: 'Old drive', detail: 'Can’t find this folder', missing: true),
    ],
  ];
  final readers = {'Mae': true, 'Jory': true, 'Sam': false, 'Guest': false};

  Future<void> add() async {
    final name = await chooseMusicFolder(context);
    if (name != null && mounted) {
      setState(
        () => folders.add((
          name: name,
          detail: 'Reading the tracks',
          missing: false,
        )),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return PhoneSettingsPage('Music', [
      PhoneGroup(
        [
          for (final folder in folders)
            PhoneRow(
              folder.name,
              subtitle: folder.detail,
              leading: WpGlyph(
                folder.missing ? Icons.error_outline : Icons.folder_outlined,
                size: 23,
                color: folder.missing
                    ? Theme.of(context).colorScheme.error
                    : tones.secondary,
              ),
              onTap: () {},
            ),
          PhoneRow(
            'Add a folder',
            leading: WpGlyph(Icons.add, size: 23, color: tones.accent),
            tint: tones.accent,
            onTap: add,
            disclosure: false,
          ),
        ],
        title: 'Folders on your server',
        footer:
            'WordPerch only reads these folders. It never changes what’s in '
            'them.',
        indent: 58,
      ),
      if (folders.isNotEmpty)
        PhoneGroup(
          [
            for (final name in readers.keys)
              PhoneToggle(
                name,
                readers[name]!,
                (value) => setState(() => readers[name] = value),
              ),
          ],
          title: 'Who can play this music',
          footer: 'You can always play it.',
        ),
    ]);
  }
}

Future<String?> chooseMusicFolder(BuildContext context) =>
    showReaderSheet<String>(
      context: context,
      backgroundColor: Colors.transparent,
      constraints: const BoxConstraints(),
      timing: SheetMotion.form,
      builder: (_) => settingsBounds(const _FolderChooser()),
    );

const _added = 'Already added';

class _FolderChooser extends StatefulWidget {
  const _FolderChooser();
  @override
  State<_FolderChooser> createState() => _FolderChooserState();
}

class _FolderChooserState extends State<_FolderChooser> {
  String? chosen = 'Radio recordings';

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Scaffold(
      backgroundColor: preferenceBackground(context, sheet: true),
      body: Stack(
        fit: StackFit.expand,
        children: [
          PhoneSettingsPage('Add a folder', sheet: true, [
            PhoneGroup(
              [
                for (final (name, detail) in const [
                  ('Albums', _added),
                  ('Audiobooks', '18 folders'),
                  ('Piano', _added),
                  ('Radio recordings', '94 files'),
                  ('Sound effects', '310 files'),
                ])
                  Opacity(
                    opacity: detail == _added ? .5 : 1,
                    child: PhoneRow(
                      name,
                      subtitle: detail,
                      leading: WpGlyph(
                        Icons.folder_outlined,
                        size: 23,
                        color: tones.secondary,
                      ),
                      trailing: PhoneCheck(name == chosen),
                      disclosure: false,
                      selected: name == chosen,
                      onTap: detail == _added
                          ? null
                          : () => setState(() => chosen = name),
                    ),
                  ),
              ],
              title: 'Music',
              footer:
                  'These are the folders WordPerch was given when your server '
                  'was set up.',
              indent: 58,
              elevated: true,
            ),
          ]),
          Positioned(
            left: 20,
            right: 20,
            bottom: 20 + MediaQuery.paddingOf(context).bottom,
            child: Center(
              child: action(
                chosen == null ? 'Choose a folder' : 'Add $chosen',
                null,
                () => Navigator.pop(context, chosen),
                primary: true,
                prominent: true,
                size: 50,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
