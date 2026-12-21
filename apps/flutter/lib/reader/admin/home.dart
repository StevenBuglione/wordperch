import 'package:material_ui/material_ui.dart';

import '../../ui/reader_segments.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'common.dart';

List<String> homeWords(String input) {
  final keys = <String>{};
  return input
      .split(',')
      .map((s) => s.trim())
      .where((v) => v.isNotEmpty && keys.add(v.toLowerCase()))
      .take(8)
      .toList();
}

class OwnerHome extends StatefulWidget {
  const OwnerHome(this.api, {super.key});
  final Api api;
  @override
  State<OwnerHome> createState() => _OwnerHomeState();
}

class _OwnerHomeState extends State<OwnerHome> {
  bool today = true;
  Future<void> addDate(OwnerSectionState page) async {
    final values = await ownerForm(context, context.words.adminAddDate, [
      OwnerField('title', context.words.adminName, hint: '2 to 40 characters'),
      OwnerField(
        'starts',
        context.words.clientFrom,
        date: true,
        hint: 'YYYY-MM-DD',
      ),
      OwnerField(
        'ends',
        context.words.clientTo,
        date: true,
        optional: true,
        hint: 'Leave blank for a single day.',
      ),
      OwnerField(
        'words',
        context.words.clientGenresOrTags,
        hint: 'Separate up to eight with commas.',
      ),
    ], ok: context.words.adminAddDate);
    if (!mounted || values == null) return;
    final name = values['title']!,
        from = values['starts']!,
        to = values['ends']!.isEmpty ? from : values['ends']!;
    final words = homeWords(values['words']!);
    final date = RegExp(r'^\d{4}-\d{2}-\d{2}$');
    if (name.length < 2 ||
        name.length > 40 ||
        words.isEmpty ||
        !date.hasMatch(from) ||
        !date.hasMatch(to) ||
        to.compareTo(from) < 0) {
      toast(context, context.words.clientCheckTheNameDatesAndTags);
      return;
    }
    await page.send(
      Operation.addAdminHomeDate,
      body: {'title': name, 'starts': from, 'ends': to, 'words': words},
    );
  }

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(widget.api, Operation.adminHome, (c, value, page) {
    void update(Json change) =>
        page.send(Operation.updateAdminHome, body: change);
    final edition = value[today ? 'today' : 'tomorrow'] as Json;
    final custom = items(value, 'dates');
    Widget theme(Json t, bool date) {
      final pinned = value['pinned'] == t['id'];
      final on = t['off'] != true;
      final title = t['title'] as String;
      return panel([
        OwnerToggle(
          title: title,
          subtitle: date
              ? {t['starts'], t['ends'], listText(t['words'])}.join(' · ')
              : [
                  t['window'],
                  if (on && t['showing'] == true) 'Today',
                ].join(' · '),
          value: on,
          onChanged: (v) => update({(v ? 'turnOn' : 'turnOff'): t['id']}),
        ),
        actions([
          TextButton.icon(
            onPressed: () => update({'pin': pinned ? '' : t['id']}),
            icon: WpGlyph(pinned ? Icons.push_pin : Icons.push_pin_outlined),
            label: Text(
              pinned ? context.words.adminUnpin : context.words.adminPin,
            ),
          ),
          if (date)
            TextButton(
              style: destructiveStyle(context),
              onPressed: () => page.send(
                Operation.removeAdminHomeDate,
                id: t['id'] as String?,
              ),
              child: Text(context.words.commonRemove),
            ),
        ]),
      ]);
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        panel([
          OwnerToggle(
            title: context.words.clientWriteRowTitlesWithYourServerS,
            subtitle: value['aiAvailable'] == true
                ? null
                : context.words.clientRequiresAServerModel,
            value: value['ai'] == true,
            onChanged: value['aiAvailable'] == true
                ? (v) => update({'ai': v})
                : null,
          ),
          OwnerToggle(
            title: context.words.clientFreezeHome,
            subtitle: value['frozen'] == null
                ? context.words.clientKeepThisEditionUntilYouUnfreezeIt
                : 'Frozen on ${value['frozen']}',
            value: value['frozen'] != null,
            onChanged: (v) => update({'frozen': v}),
          ),
        ]),
        section(
          context.words.adminHomePreview,
          '${edition['day']} · ${edition['source'] == 'model' ? 'Server model' : 'Rules'}',
        ),
        if (displayOf(context).readerChrome &&
            MediaQuery.textScalerOf(context).scale(16) <= 22)
          ReaderSegments(
            values: {
              true: context.words.adminHomeToday,
              false: context.words.adminHomeTomorrow,
            },
            selected: today,
            choose: (now) => setState(() => today = now),
          )
        else
          actions([
            for (final now in [true, false])
              ChoiceChip(
                label: Text(
                  now
                      ? context.words.adminHomeToday
                      : context.words.adminHomeTomorrow,
                ),
                selected: today == now,
                onSelected: (_) => setState(() => today = now),
              ),
          ]),
        gap(14),
        for (final row in items(edition, 'rows'))
          panel([
            text(row['title'] as String, 17, bold: true),
            Text('${row['books']} books · ${row['why']}'),
            Text(listText(row['sample'])),
          ]),
        section(context.words.clientThemes),
        for (final t in items(value, 'themes')) theme(t, false),
        section(context.words.adminHomeYourDates),
        for (final t in custom) theme(t, true),
        if (custom.isEmpty) Text(context.words.clientNoDatesYet),
        actions([
          TextButton.icon(
            onPressed: () => addDate(page),
            icon: const WpGlyph(Icons.add),
            label: Text(context.words.adminAddDate),
          ),
        ]),
      ],
    );
  });
}
