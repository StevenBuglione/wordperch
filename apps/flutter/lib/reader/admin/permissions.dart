import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_choice.dart';
import 'common.dart';

const accessRights = {
  'download': 'Download books',
  'upload': 'Upload files',
  'metadata': 'Edit metadata',
  'intelligence': 'Intelligence',
};
const limitOptions = {
  'dailyRequests': [null, 10, 25, 50, 100],
  'monthlyRequests': [null, 100, 300, 600, 1000],
};
bool validLimits(Json rights) {
  final daily = rights['dailyRequests'] as int?,
      monthly = rights['monthlyRequests'] as int?;
  return daily == null || monthly == null || daily <= monthly;
}

String usageLabel(Json u) {
  final limit = (u['limits'] as Json?)?['monthly'];
  return '${u['month'] ?? 0}${limit == null ? "" : " of $limit"} requests in 30 days';
}

String price(Json cost) {
  final currency = cost['currency'] as String;
  final amount = cost['amount'] as int;
  final shown = amount > 0 && amount < 50
      ? '<0.0001'
      : (amount / 1000000).toStringAsFixed(
          amount > 0 && amount < 10000 ? 4 : 2,
        );
  return '${cost['estimated'] == true ? "About " : ""}$shown $currency';
}

class ReaderPermissions extends StatefulWidget {
  const ReaderPermissions(this.api, this.id, this.name, {super.key});
  final Api api;
  final String id, name;
  @override
  State<ReaderPermissions> createState() => _ReaderPermissionsState();
}

class _ReaderPermissionsState extends State<ReaderPermissions> {
  late Future<Json> pending = load();
  Json? draft;
  bool saving = false, dirty = false;
  String? failure;
  Map<String, String> get path => {'id': widget.id};
  Future<Json> load() =>
      widget.api.get(Operation.adminReaderPermissions, path: path);
  void put(String key, Object? value) => setState(() {
    draft![key] = value;
    dirty = true;
  });
  Future<void> save(Operation op, {Json? body, bool exit = false}) async {
    if (saving) return;
    setState(() {
      saving = true;
      failure = null;
    });
    try {
      final result = await widget.api.get(op, path: path, body: body);
      if (!mounted) return;
      if (exit) {
        Navigator.pop(context);
        return;
      }
      if (op == Operation.useGroupPermissions) {
        draft = null;
        dirty = false;
      }
      pending = Future.value(result);
    } on Object catch (e) {
      failure = humanError(e);
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (displayOf(context).readerChrome)
        SettingsHeading(
          context.words.adminPermissions,
          leading: circle(context.words.commonClose, Icons.close_rounded, () {
            if (!saving) Navigator.pop(context);
          }),
        )
      else
        Row(
          children: [
            Expanded(
              child: text(
                context.words.adminPermissions,
                22,
                bold: true,
                phone: PhoneText.lead,
              ),
            ),
            IconButton(
              tooltip: context.words.commonClose,
              onPressed: saving ? null : () => Navigator.pop(context),
              icon: const WpGlyph(Icons.close),
            ),
          ],
        ),
      Text(widget.name),
      Pending(
        pending,
        buildControls,
        retry: () => setState(() {
          pending = load();
        }),
      ),
    ],
  );
  Widget buildControls(Json value) {
    final rights = draft ??= {
      ...value['permissions'] as Json? ?? <String, dynamic>{},
    };
    final selected = rights['libraries'] as List?;
    final options = items(value, 'libraries');
    final libraries = <Object?>{...?selected};
    final usage = value['usage'] as Json?;
    final email = value['signInEmail'] as String? ?? '';
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(context.words.adminPlaceLibraries),
        OwnerToggle(
          title: context.words.adminPermissionsAllLibraries,
          subtitle:
              context.words.clientIncludesNewLibrariesAvailableToThisReader,
          value: selected == null,
          onChanged: (v) =>
              put('libraries', v ? null : options.map((l) => l['id']).toList()),
        ),
        if (selected != null)
          for (final l in options)
            CheckboxListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(l['name'] as String),
              value: libraries.contains(l['id']),
              onChanged: (yes) {
                if (yes == true) {
                  libraries.add(l['id']);
                } else {
                  libraries.remove(l['id']);
                }
                put('libraries', libraries.toList());
              },
            ),
        if (value['librariesAvailable'] == false)
          Text(context.words.clientKavitaCouldNotListTheseLibrariesThe),
        section(context.words.adminPermissionsAllowed),
        for (final permission in accessRights.entries)
          if (!displayOf(context).mobile || permission.key != 'intelligence')
            OwnerToggle(
              title: permission.value,
              value: rights[permission.key] != false,
              onChanged: (v) => put(permission.key, v),
            ),
        section(context.words.adminPermissionsLimits),
        for (final option in limitOptions.entries)
          if (displayOf(context).readerChrome)
            PhoneChoice<String>(
              option.key == 'dailyRequests'
                  ? context.words.adminPermissionsEachDay
                  : context.words.adminPermissionsEachMonth,
              {
                for (final n in <int?>{
                  ...option.value,
                  rights[option.key] as int?,
                })
                  n?.toString() ?? 'none':
                      n?.toString() ?? context.words.clientUntilRemoved,
              },
              rights[option.key]?.toString() ?? 'none',
              (v) => put(option.key, v == 'none' ? null : int.parse(v)),
            )
          else ...[
            Text(
              option.key == 'dailyRequests'
                  ? context.words.adminPermissionsEachDay
                  : context.words.adminPermissionsEachMonth,
            ),
            actions([
              for (final n in <int?>{
                ...option.value,
                rights[option.key] as int?,
              })
                ChoiceChip(
                  selected: rights[option.key] == n,
                  onSelected: (_) => put(option.key, n),
                  label: Text(n?.toString() ?? 'No limit'),
                ),
            ]),
            gap(14),
          ],
        if (usage != null) ...[
          Text(
            '${usage["day"] ?? 0} requests in 24 hours · ${usageLabel(usage)}',
          ),
          for (final cost in items(usage, 'costs')) Text(price(cost)),
          if ((usage['unpriced'] as int? ?? 0) > 0)
            Text('${usage['unpriced']} without reported prices'),
          if ((usage['uncertain'] as int? ?? 0) > 0)
            Text('${usage['uncertain']} unconfirmed'),
        ],
        if (!validLimits(rights))
          Text(context.words.clientTheDailyLimitCannotExceedTheMonthly),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 12),
          child: FilledButton(
            style: FilledButton.styleFrom(
              visualDensity: VisualDensity.standard,
              minimumSize: const Size(44, 50),
            ),
            onPressed: dirty && !saving && validLimits(rights)
                ? () => save(
                    Operation.changeAdminReaderPermissions,
                    body: Map.of(rights),
                    exit: true,
                  )
                : null,
            child: Text(context.words.clientSavePermissions),
          ),
        ),
        section(context.words.adminColumnSignIn),
        if (value['setBy'] == 'groups')
          Text('Managed by groups · ${listText(value['groups'])}'),
        if (value['setBy'] == 'owner' && value['oidcLinked'] == true)
          actions([
            TextButton(
              onPressed: saving
                  ? null
                  : () => save(Operation.useGroupPermissions),
              child: Text(context.words.clientUseGroupPermissions),
            ),
          ]),
        if (email.isNotEmpty) SelectableText(email),
        actions([
          TextButton(
            onPressed: saving
                ? null
                : () async {
                    final v = await ownerForm(
                      context,
                      context.words.adminSignInEmail,
                      [
                        OwnerField(
                          'email',
                          context.words.clientEmail,
                          value: email,
                          optional: true,
                          hint: 'Leave blank to clear the saved email.',
                        ),
                      ],
                    );
                    if (v != null && mounted) {
                      await save(
                        Operation.setReaderSignInEmail,
                        body: {
                          'email': v['email']!.isEmpty ? null : v['email'],
                        },
                      );
                    }
                  },
            child: Text(context.words.adminSignInEmail),
          ),
          if (value['oidcLinked'] == true)
            TextButton(
              onPressed: saving
                  ? null
                  : () => save(Operation.unlinkReaderProviderAccount),
              child: Text(context.words.adminUnlink),
            ),
        ]),
        if (failure != null) Text(failure!),
      ],
    );
  }
}
