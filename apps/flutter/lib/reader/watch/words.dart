import '../../data/films.dart';
import '../../domain/film_kind.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import '../returning/words.dart';

export '../tv/pause/line.dart' show pauseClock;

int _minutes(int ms) => (ms / 60000).round();

String filmTime(ReaderStrings words, int ms) =>
    spelledTime(words, _minutes(ms) < 1 ? 1 : _minutes(ms));

extension FilmPlaces on VideoCard {
  int? get lengthMs => place?.durationMs ?? durationMs;
  bool get started => (place?.going ?? false) && (place?.positionMs ?? 0) > 0;
  bool get seen => (place?.watched ?? false) && !started;

  double? get share {
    final whole = lengthMs;
    if (!started || whole == null || whole <= 0) return null;
    return (place!.positionMs / whole).clamp(0.0, 1.0);
  }

  String? length(ReaderStrings words) => switch (lengthMs) {
    final ms? when ms > 0 => filmTime(words, ms),
    _ => null,
  };

  String? left(ReaderStrings words) {
    final whole = lengthMs;
    if (!started || whole == null || whole <= place!.positionMs) return null;
    return timeLeft(words, filmTime(words, whole - place!.positionMs));
  }

  String? note(ReaderStrings words) =>
      left(words) ?? (seen ? words.watchWatched : length(words));

  String? stopped(ReaderStrings words, {DateTime? now}) {
    final place = this.place, device = deviceSaid(words, place?.device);
    if (!started || device == null) return null;
    final away = (now ?? DateTime.now()).difference(
      DateTime.fromMillisecondsSinceEpoch(place!.changedAt * 1000),
    );
    return words.watchStopped(device, timeAgo(words, away));
  }

  bool get isSeries => kind == VideoKind.series || kind == VideoKind.season;
}

String timeAgo(ReaderStrings words, Duration away) => switch (away) {
  < const Duration(minutes: 1) => words.settingsAgoNow,
  < const Duration(hours: 1) => words.settingsAgoMinutes(away.inMinutes),
  < const Duration(days: 1) => words.settingsAgoHours(away.inHours),
  _ => ReturnWords(words).ago(away),
};

extension FilmWithin on VideoWithin {
  String? long(ReaderStrings words) => switch ((season, episode)) {
    (final season?, final episode?) when season > 0 => words.watchSeasonEpisode(
      season,
      episode,
    ),
    (_, final episode?) => words.watchEpisode(episode),
    _ => null,
  };

  String? short(ReaderStrings words) => switch ((season, episode)) {
    (final season?, final episode?) when season > 0 => words.watchShortEpisode(
      season,
      episode,
    ),
    (_, final episode?) => words.watchEpisode(episode),
    _ => null,
  };
}

String filmName(ReaderStrings words, VideoCard card) => switch (card.within) {
  final within? => within.title,
  null => card.title,
};

String filmsTitle(ReaderStrings words, Films films) =>
    switch ((films.films, films.series)) {
      (true, false) => words.watchFilms,
      (false, true) => words.watchTvSeries,
      _ => words.watchFilmsAndSeries,
    };

String filmFault(ReaderStrings words, VideoFile file) {
  final kind = filmKindOf(file.mediaType, file.picture, file.sounds);
  final picture = kind.picture;
  if (picture == null) return words.watchFaultUnread(kind.file);
  final inside = kind.sounds.isEmpty
      ? words.watchFaultPicture(kind.file, picture)
      : words.watchFaultBoth(kind.file, picture, kind.sounds.join(', '));
  return '$inside ${kind.usual ? words.watchFaultDamaged : words.watchFaultKind}';
}

String filmSilent(ReaderStrings words, VideoFile? file) => switch (file) {
  final file? when file.sounds.isNotEmpty => words.watchSilentKind(
    filmKindOf(file.mediaType, file.picture, file.sounds).sounds.join(', '),
  ),
  _ => words.watchSilent,
};

String filmKind(ReaderStrings words, VideoCard card) => [
  card.isSeries ? words.watchTvSeries : words.watchFilm,
  if (card.year case final year?) '$year',
].join(' · ');

String filmSpoken(ReaderStrings words, VideoCard card) => [
  filmName(words, card),
  ?card.within?.long(words),
  if (card.within != null) card.title,
  ?card.note(words),
].join(', ');

String seasonName(ReaderStrings words, VideoSeason season) =>
    switch (season.number) {
      0 => words.watchSpecials,
      final number? => words.watchSeason(number),
      null => season.title,
    };

List<String> filmFacts(ReaderStrings words, VideoWork work) {
  final card = work.card, seasons = work.seasons.length;
  return [
    ...work.genres.take(2),
    if (card.year case final year?) '$year',
    if (seasons == 1)
      words.watchOneSeason
    else if (seasons > 1)
      words.watchSeasons(seasons)
    else
      ?card.length(words),
  ];
}

String sceneName(ReaderStrings words, VideoMark mark, int index) =>
    switch (mark.title?.trim()) {
      final title? when title.isNotEmpty => title,
      _ => words.watchScene(index + 1),
    };

String sceneTime(ReaderStrings words, VideoMark mark) =>
    mark.startMs < 1000 ? words.watchStart : filmTime(words, mark.startMs);
