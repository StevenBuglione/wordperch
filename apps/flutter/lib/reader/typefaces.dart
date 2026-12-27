import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/device_picker.dart'
    if (dart.library.js_interop) '../data/web_picker.dart'
    as picker;
import '../data/reader_fonts.dart';
import '../domain/reader_font.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'settings/form_sheet.dart';
import 'settings/heading.dart';
import 'settings/item.dart';
import 'settings/pane.dart';
import 'settings/phone_rows.dart';

String _problem(ReaderStrings w, Object e) => switch (e) {
  ApiFailure(code: 'font_too_large' || 'request_too_large') =>
    w.readerFontTooLarge,
  ApiFailure(code: 'font_collection') => w.readerFontCollection,
  ApiFailure(code: 'font_limit') => w.readerFontLimit,
  ApiFailure(code: 'font_unreadable') => w.readerFontUnreadable,
  ApiFailure(code: 'font_bad_name') => w.settingsFontBadName,
  ApiFailure(code: 'font_not_found') => w.readerFontGone,
  _ => humanError(e),
};

class Typefaces extends StatefulWidget {
  const Typefaces(this.fonts, {super.key});
  final ReaderFonts fonts;
  @override
  State<Typefaces> createState() => _Typefaces();
}

class _Typefaces extends State<Typefaces> {
  late Future<FontCatalog> result = widget.fonts.refresh();
  bool busy = false;
  Future<void> add() async {
    if (busy || widget.fonts.api.isDisplay) return;
    setState(() => busy = true);
    try {
      final bytes = await picker.pickFont();
      if (!mounted || bytes == null) return;
      await widget.fonts.upload(bytes);
      if (mounted) setState(() => result = widget.fonts.ensure());
    } on Object catch (e) {
      if (mounted) toast(context, _problem(context.words, e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> show(String family) async {
    await openPreference<void>(context, _Family(widget.fonts, family));
    if (mounted) setState(() => result = widget.fonts.ensure());
  }

  String summary(List<ReaderFont> group) {
    final scripts = group.expand((f) => f.scripts).toSet();
    return [
      group.length == 1
          ? group.first.style
          : context.words.readerFontStyles(group.length, group.length),
      ...scripts,
    ].join(', ');
  }

  List<Widget> phoneGroups(FontCatalog data) {
    final w = context.words;
    final used = w.figures((data.used / 1048576).toStringAsFixed(1));
    return [
      PhoneGroup([
        if (data.faces.isEmpty)
          PhoneRow(w.settingsNoFonts, tint: Tones.of(context).secondary)
        else
          for (final group in data.families.entries)
            PhoneRow(
              group.key,
              subtitle: summary(group.value),
              onTap: busy ? null : () => show(group.key),
            ),
        SettingsItem(
          w.clientAddFont,
          action: SettingAction.perform,
          onTap: busy ? null : add,
        ),
      ], footer: w.clientTTFOTFWOFFOrWOFF2UpTo),
      PhoneGroup([
        PhoneRow(
          w.settingsFontRoom,
          value: w.addingSentOf(used, data.maxTotalBytes ~/ 1048576),
          subtitle: w.readerFontFiles(data.faces.length, data.maxFonts),
        ),
      ]),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final tv = widget.fonts.api.isDisplay || displayOf(context).couch;
    return Subpage.flowing(
      (w) => w.settingsYourFonts,
      (context) => Pending(
        result,
        (data) => Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: tv ? 960 : settingsColumn(context, 680),
            ),
            child: displayOf(context).mobile
                ? ListView(
                    padding:
                        accountInsets(context) + HeadingRoom.inset(context),
                    children: phoneGroups(data),
                  )
                : ListView(
                    padding: flowInsets(context, const EdgeInsets.all(20)),
                    children: [
                      if (!tv)
                        ListTile(
                          leading: const WpGlyph(Icons.add),
                          title: Text(context.words.clientAddFont),
                          onTap: busy ? null : add,
                        ),
                      if (busy) const LinearProgressIndicator(),
                      ListTile(
                        title: Text(context.words.settingsFontRoom),
                        subtitle: Text(
                          context.words.readerFontFilesRoom(
                            data.faces.length,
                            data.maxFonts,
                            context.words.figures(
                              (data.used / 1048576).toStringAsFixed(1),
                            ),
                            data.maxTotalBytes ~/ 1048576,
                          ),
                        ),
                      ),
                      Padding(
                        padding: const EdgeInsets.all(16),
                        child: Text(
                          tv
                              ? context.words.settingsFontsElsewhereTv
                              : context.words.clientTTFOTFWOFFOrWOFF2UpTo,
                        ),
                      ),
                      if (data.faces.isEmpty)
                        ListTile(title: Text(context.words.settingsNoFonts)),
                      for (final group in data.families.entries)
                        ListTile(
                          title: Text(
                            group.key,
                            style: TextStyle(
                              fontSize: tv ? 25 : onPhone(context, 17, 18),
                            ),
                          ),
                          subtitle: Text(summary(group.value)),
                          trailing: const WpGlyph(Icons.chevron_right),
                          onTap: busy ? null : () => show(group.key),
                        ),
                    ],
                  ),
          ),
        ),
        retry: () => setState(() => result = widget.fonts.refresh()),
      ),
    );
  }
}

class _Family extends StatefulWidget {
  const _Family(this.fonts, this.initial);
  final ReaderFonts fonts;
  final String initial;
  @override
  State<_Family> createState() => _FamilyState();
}

class _FamilyState extends State<_Family> {
  late String name = widget.initial;
  late final label = TextEditingController(text: name);
  late Future<String?> sample = widget.fonts.load('font:$name');
  bool busy = false;
  @override
  void dispose() {
    label.dispose();
    super.dispose();
  }

  Future<void> update(ReaderFont face, {bool remove = false}) async {
    if (busy || widget.fonts.api.isDisplay) return;
    final next = label.text.trim();
    if (!remove && next == name) return;
    if (remove &&
        !await confirmChange(
          context,
          (w) => w.settingsRemoveNamedTitle(face.style),
          (w) => w.clientTheFileWillBeRemovedFromYour,
          (w) => w.commonRemove,
        )) {
      return;
    }
    if (!mounted) return;
    setState(() => busy = true);
    try {
      await holdPage(
        context,
        () => remove
            ? widget.fonts.remove(face.id)
            : widget.fonts.rename(face.id, next),
      );
      if (!remove) name = next;
      if (!mounted) return;
      if (!widget.fonts.catalog!.families.containsKey(name)) {
        leavePage(context);
        return;
      }
      sample = widget.fonts.load('font:$name');
    } on Object catch (e) {
      if (mounted) toast(context, _problem(context.words, e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  List<Widget> phoneGroups(
    DeviceStyle? style,
    FontCatalog catalog,
    List<ReaderFont> faces,
    bool chosen,
    bool han,
  ) {
    final w = context.words;
    if (faces.isEmpty) return [Notice(w.settingsTypefaceRemoved)];
    return [
      PhoneGroup([
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 18, 20, 18),
          child: FutureBuilder(
            future: sample,
            builder: (c, state) => Text(
              state.hasError
                  ? _problem(context.words, state.error!)
                  : han
                  ? w.settingsFontSampleHan
                  : w.settingsPreviewText,
              style: TextStyle(
                fontFamily: state.data ?? 'Newsreader',
                fontSize: 22,
                height: 1.4,
                color: Tones.of(c).ink,
              ),
            ),
          ),
        ),
      ]),
      if (style != null)
        PhoneGroup([
          if (chosen)
            PhoneRow(
              w.settingsYourTypeface,
              trailing: WpGlyph(Icons.check, color: Tones.of(context).accent),
            )
          else
            SettingsItem(
              context.words.settingsReadIn(name),
              action: SettingAction.perform,
              onTap: busy
                  ? null
                  : () => style.change(
                      (s) => s.set('font', catalog.stamp('font:$name')),
                    ),
            ),
        ], footer: w.clientForThisDeviceYouCanChooseAnother),
      PhoneGroup([
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 20),
          child: Semantics(
            container: true,
            label: w.settingsTypefaceName,
            child: TextField(
              controller: label,
              enabled: !busy,
              textInputAction: TextInputAction.done,
              onSubmitted: (_) => update(faces.first),
              style: type(17, color: Tones.of(context).ink),
              decoration: preferenceInput(context, w.settingsTypefaceName),
            ),
          ),
        ),
        SettingsItem(
          w.settingsRename,
          action: SettingAction.perform,
          onTap: busy ? null : () => update(faces.first),
        ),
      ], title: w.settingsTypefaceName),
      for (final face in faces)
        PhoneGroup([
          PhoneRow(
            face.style,
            subtitle: context.words.readerFontWeight(face.weight),
            value: '${(face.size / 1024).ceil()} KB',
          ),
          SettingsItem(
            w.commonRemove,
            action: SettingAction.destructive,
            onTap: busy ? null : () => update(face, remove: true),
          ),
        ]),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context);
    final tv = widget.fonts.api.isDisplay || displayOf(context).couch;
    final catalog = widget.fonts.catalog!;
    final faces = catalog.families[name] ?? [];
    final chosen =
        catalog.current(style?.settings.get('font') ?? 'newsreader') ==
        'font:$name';
    final han = faces.any((f) => f.scripts.contains('Han'));
    if (displayOf(context).mobile) {
      return Subpage.flowing(
        (_) => name,
        (context) => ListView(
          padding: accountInsets(context) + HeadingRoom.inset(context),
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          children: phoneGroups(style, catalog, faces, chosen, han),
        ),
      );
    }
    return Subpage.flowing(
      (_) => name,
      (context) => Center(
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: tv ? 960 : settingsColumn(context, 680),
          ),
          child: ListView(
            padding: flowInsets(context, const EdgeInsets.all(20)),
            children: [
              if (faces.isEmpty)
                Notice(context.words.settingsTypefaceRemoved)
              else ...[
                Container(
                  padding: const EdgeInsets.all(20),
                  decoration: BoxDecoration(
                    color: Tones.of(context).control,
                    borderRadius: BorderRadius.circular(18),
                  ),
                  child: FutureBuilder(
                    future: sample,
                    builder: (c, state) => Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(context.words.settingsFontSample),
                        gap(8),
                        Text(
                          han
                              ? context.words.settingsFontSampleHan
                              : context.words.settingsPreviewText,
                          style: TextStyle(
                            fontFamily: state.data ?? 'Newsreader',
                            fontSize: tv ? 30 : 20,
                            height: 1.4,
                          ),
                        ),
                        if (state.hasError)
                          Text(_problem(context.words, state.error!))
                        else if (!state.hasData)
                          const LinearProgressIndicator(),
                      ],
                    ),
                  ),
                ),
                if (style != null)
                  ListTile(
                    title: Text(
                      chosen
                          ? context.words.settingsYourTypeface
                          : context.words.settingsReadIn(name),
                    ),
                    subtitle: Text(
                      context.words.clientForThisDeviceYouCanChooseAnother,
                    ),
                    trailing: chosen
                        ? const WpGlyph(Icons.check)
                        : Text(context.words.settingsUse),
                    onTap: busy || chosen
                        ? null
                        : () => style.change(
                            (s) => s.set('font', catalog.stamp('font:$name')),
                          ),
                  ),
                if (busy) const LinearProgressIndicator(),
                for (final f in faces)
                  ListTile(
                    title: Text(f.style),
                    subtitle: Text(
                      '${f.weight} · ${(f.size / 1024).ceil()} KB',
                    ),
                    trailing: tv
                        ? null
                        : IconButton(
                            tooltip: context.words.adminRemoveNamed(f.style),
                            icon: const WpGlyph(Icons.delete_outline),
                            onPressed: busy
                                ? null
                                : () => update(f, remove: true),
                          ),
                  ),
                if (!tv) ...[
                  gap(20),
                  TextField(
                    controller: label,
                    decoration: InputDecoration(
                      labelText: context.words.settingsTypefaceName,
                    ),
                    enabled: !busy,
                  ),
                  gap(14),
                  Align(
                    alignment: Alignment.centerRight,
                    child: FilledButton(
                      onPressed: busy ? null : () => update(faces.first),
                      child: Text(context.words.settingsRename),
                    ),
                  ),
                ],
              ],
            ],
          ),
        ),
      ),
    );
  }
}
