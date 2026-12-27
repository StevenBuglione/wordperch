import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' show AdminVideo, VideoReaders;
import '../../data/films.dart' show Films;
import '../../domain/owner_place.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'plugin_folders.dart';
import 'who.dart';

class OwnerVideo extends StatefulWidget {
  const OwnerVideo(this.api, this.open, {super.key});
  final Api api;
  final void Function(OwnerPlace place) open;

  static final _offers = Expando<bool>();
  static bool? known(Api api) => _offers[api];
  static Future<bool> offered(Api api) async {
    try {
      final video = await ApiCalls(api).getAdminVideo();
      return _offers[api] = video.sources.isNotEmpty;
    } on ApiFailure catch (failure) {
      return failure.status == 404 ? _offers[api] = false : known(api) ?? false;
    }
  }

  @override
  State<OwnerVideo> createState() => _OwnerVideoState();
}

class _OwnerVideoState extends State<OwnerVideo> {
  late final people = findPeople(widget.api);

  void _allow(
    OwnerSectionState page,
    String source,
    Set<String> readers, [
    String? section,
  ]) => page.change(
    () => ApiCalls(page.api).setAdminVideoReaders(
      source: source,
      body: VideoReaders(readers: readers.toList(), section: section),
    ),
  );

  @override
  Widget build(BuildContext context) => OwnerSection(
    widget.api,
    Operation.getAdminVideo,
    poll: const Duration(seconds: 2),
    pollWhile: (data) => AdminVideo.fromJson(
      data,
    ).sources.any((source) => PluginFolderGroup.reading(source.folders)),
    (context, data, page) {
      final w = context.words, video = AdminVideo.fromJson(data);
      if (video.sources.isEmpty) {
        return PhoneGroup([
          PhoneRow(
            w.musicGetPlugin,
            tint: Tones.of(context).accent,
            onTap: () => widget.open(OwnerPlace.plugins),
          ),
        ], footer: w.screenNoPlugin);
      }
      if (video.sources.any((one) => PluginFolderGroup.reading(one.folders))) {
        Films.expectMore(widget.api);
      }
      final only = video.sources.length == 1;
      return FutureBuilder<People>(
        future: people,
        builder: (context, found) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final source in video.sources) ...[
              if (source.folders case final folders?)
                PluginFolderGroup(
                  source.id,
                  folders,
                  page,
                  title: only ? null : source.name_,
                  changed: () => Films.expectMore(widget.api),
                ),
              if (found.data case final people?)
                if (source.sections.length > 1)
                  for (final part in source.sections)
                    WhoGroup(
                      w.screenWhoOf(part.name_),
                      people,
                      part.readers.toSet(),
                      (readers) => _allow(page, source.id, readers, part.id),
                    )
                else
                  WhoGroup(
                    only ? w.screenWho : w.screenWhoOf(source.name_),
                    people,
                    source.readers.toSet(),
                    (readers) => _allow(page, source.id, readers),
                  ),
            ],
            if (found.hasError) Notice(humanError(found.error!)),
          ],
        ),
      );
    },
  );
}
