import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../../data/music_shelf.dart' show letOwnerListen;
import '../../ui/glass_menu.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'common.dart';

class PluginFolderGroup extends StatelessWidget {
  const PluginFolderGroup(
    this.plugin,
    this.given,
    this.page, {
    this.title,
    this.changed,
    super.key,
  });
  final String plugin;
  final PluginFolders given;
  final OwnerSectionState page;
  final String? title;
  final VoidCallback? changed;

  static bool reading(PluginFolders? given) =>
      given != null && given.folders.any(_reading);

  static bool _reading(PluginFolder folder) =>
      folder.problem == null && (folder.lookedAt == null || folder.waiting > 0);

  static String _name(ReaderStrings w, String directory) =>
      directory.isEmpty ? w.foldersWhole : directory;

  static String _state(BuildContext context, PluginFolder folder) {
    final w = context.words;
    String number(int n) => MaterialLocalizations.of(context).formatDecimal(n);
    if (folder.problem case final problem?) {
      return switch (problem) {
        'folder_too_large' => w.foldersTooLarge,
        'reader_unavailable' => w.foldersUnreadable,
        _ => w.foldersMissing,
      };
    }
    if (_reading(folder)) {
      return folder.waiting == 0
          ? w.foldersReading
          : w.foldersReadingSome(
              number(folder.ready),
              number(folder.ready + folder.waiting),
            );
    }
    if (folder.ready == 0 && folder.unreadable == 0) return w.foldersEmpty;
    return [
      w.foldersReady(folder.ready, number(folder.ready)),
      if (folder.unreadable > 0)
        w.foldersUnusable(folder.unreadable, number(folder.unreadable)),
    ].join(' · ');
  }

  Future<void> _add(BuildContext context) async {
    final directory = await showReaderSheet<String>(
      context: context,
      backgroundColor: Colors.transparent,
      constraints: const BoxConstraints(),
      timing: SheetMotion.form,
      builder: (_) => settingsBounds(PluginFolderChooser(given)),
    );
    if (directory == null || !page.mounted) return;
    await page.change(() async {
      await page.api.call(
        Operation.addAdminPluginFolder,
        path: {'id': plugin},
        body: PluginFolderChoice(directory: directory).toJson(),
      );
      await letOwnerListen(page.api, plugin);
    });
    changed?.call();
  }

  Future<void> _manage(BuildContext anchor, PluginFolder folder) async {
    final w = anchor.words;
    final remove = await showGlassMenu<bool>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      width: 270,
      items: [
        GlassMenuItem(false, w.foldersLookAgain, Icons.refresh),
        GlassMenuItem(
          true,
          w.foldersRemove,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (remove == null || !page.mounted) return;
    if (!remove) {
      await page.send(Operation.lookAdminPluginFolders, path: {'id': plugin});
      changed?.call();
      return;
    }
    if (await confirm(
          page.context,
          (w) => w.foldersRemoveQuestion(_name(w, folder.directory)),
          (w) => w.foldersRemoveNote,
          (w) => w.commonRemove,
        ) &&
        page.mounted) {
      await page.send(
        Operation.removeAdminPluginFolder,
        path: {'id': plugin, 'folder': folder.id},
      );
      changed?.call();
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    return PhoneGroup(
      [
        for (final folder in given.folders)
          Builder(
            builder: (anchor) => PhoneRow(
              _name(w, folder.directory),
              subtitle: _state(context, folder),
              leading: WpGlyph(
                folder.problem != null
                    ? Icons.error_outline
                    : Icons.folder_outlined,
                size: 23,
                color: folder.problem != null
                    ? Theme.of(context).colorScheme.error
                    : tones.secondary,
              ),
              onTap: () => _manage(anchor, folder),
              menu: true,
            ),
          ),
        if (given.reachable)
          PhoneRow(
            w.foldersAdd,
            leading: WpGlyph(Icons.add, size: 23, color: tones.accent),
            tint: tones.accent,
            onTap: () => _add(context),
            disclosure: false,
          )
        else if (given.folders.isEmpty)
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 16, 18, 16),
            child: text(
              w.foldersNotGiven,
              PhoneType.row,
              height: 1.3,
              tracking: -.12,
            ),
          ),
      ],
      title: title ?? given.label,
      footer: w.foldersNote,
      indent: 58,
    );
  }
}

class PluginFolderChooser extends StatefulWidget {
  const PluginFolderChooser(this.given, {super.key});
  final PluginFolders given;
  @override
  State<PluginFolderChooser> createState() => _PluginFolderChooserState();
}

class _PluginFolderChooserState extends State<PluginFolderChooser> {
  String? chosen;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context), w = context.words;
    final added = [
      for (final folder in widget.given.folders)
        if (folder.directory.isNotEmpty) folder.directory,
    ];
    final free = widget.given.available;
    final names = [...added, ...free]
      ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
    final none = widget.given.folders.isEmpty;
    Widget row(String directory, String name) {
      final taken = added.contains(directory);
      return Opacity(
        opacity: taken ? .5 : 1,
        child: PhoneRow(
          name,
          subtitle: taken ? w.foldersAdded : null,
          leading: WpGlyph(
            Icons.folder_outlined,
            size: 23,
            color: tones.secondary,
          ),
          trailing: PhoneCheck(directory == chosen),
          disclosure: false,
          selected: directory == chosen,
          onTap: taken ? null : () => setState(() => chosen = directory),
        ),
      );
    }

    final picked = chosen;
    return Scaffold(
      backgroundColor: preferenceBackground(context, sheet: true),
      body: Stack(
        fit: StackFit.expand,
        children: [
          PhoneSettingsPage(w.foldersAdd, sheet: true, [
            if (widget.given.help case final help?)
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 20, 18),
                child: text(help, PhoneType.note, color: muted, height: 1.3),
              ),
            if (none) PhoneGroup([row('', w.foldersWhole)], elevated: true),
            if (names.isNotEmpty)
              PhoneGroup(
                [for (final name in names) row(name, name)],
                title: w.foldersChooseFrom,
                footer: free.isEmpty ? w.foldersNoneLeft : w.foldersGiven,
                indent: 58,
                elevated: true,
              ),
            gap(76),
          ]),
          if (picked != null)
            Positioned(
              left: 20,
              right: 20,
              bottom: 20 + MediaQuery.paddingOf(context).bottom,
              child: Center(
                child: action(
                  picked.isEmpty
                      ? w.foldersAddWhole
                      : w.foldersAddNamed(picked),
                  null,
                  () => Navigator.pop(context, picked),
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
