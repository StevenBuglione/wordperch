import 'package:flutter/material.dart';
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
    final values = await ownerForm(context, 'Add date', const [
      OwnerField('title', 'Name', hint: '2 to 40 characters'),
      OwnerField('starts', 'From', hint: 'YYYY-MM-DD'),
      OwnerField(
        'ends',
        'To',
        optional: true,
        hint: 'Leave blank for a single day.',
      ),
      OwnerField(
        'words',
        'Genres or tags',
        hint: 'Separate up to eight with commas.',
      ),
    ], ok: 'Add date');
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
        !date.hasMatch(to)) {
      toast(context, 'Check the name, dates and tags.');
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
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(title),
          subtitle: Text(
            date
                ? {t['starts'], t['ends'], listText(t['words'])}.join(' · ')
                : [
                    t['window'],
                    if (on && t['showing'] == true) 'Today',
                  ].join(' · '),
          ),
          value: on,
          onChanged: (v) => update({(v ? 'turnOn' : 'turnOff'): t['id']}),
        ),
        actions([
          TextButton.icon(
            onPressed: () => update({'pin': pinned ? '' : t['id']}),
            icon: Icon(pinned ? Icons.push_pin : Icons.push_pin_outlined),
            label: Text(pinned ? 'Unpin' : 'Pin'),
          ),
          if (date)
            TextButton(
              onPressed: () => page.send(
                Operation.removeAdminHomeDate,
                id: t['id'] as String?,
              ),
              child: const Text('Remove'),
            ),
        ]),
      ]);
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        panel([
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Write row titles with your server’s model'),
            subtitle: value['aiAvailable'] == true
                ? null
                : const Text('Requires a server model.'),
            value: value['ai'] == true,
            onChanged: value['aiAvailable'] == true
                ? (v) => update({'ai': v})
                : null,
          ),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Freeze Home'),
            subtitle: Text(
              value['frozen'] == null
                  ? 'Keep this edition until you unfreeze it.'
                  : 'Frozen on ${value['frozen']}',
            ),
            value: value['frozen'] != null,
            onChanged: (v) => update({'frozen': v}),
          ),
        ]),
        section(
          'Preview',
          '${edition['day']} · ${edition['source'] == 'model' ? 'Server model' : 'Rules'}',
        ),
        actions([
          for (final now in [true, false])
            ChoiceChip(
              label: Text(now ? 'Today' : 'Tomorrow'),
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
        section('Themes'),
        for (final t in items(value, 'themes')) theme(t, false),
        section('Your dates'),
        for (final t in custom) theme(t, true),
        if (custom.isEmpty) const Text('No dates yet.'),
        actions([
          TextButton.icon(
            onPressed: () => addDate(page),
            icon: const Icon(Icons.add),
            label: const Text('Add date'),
          ),
        ]),
      ],
    );
  });
}
