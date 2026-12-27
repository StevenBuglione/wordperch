typedef FilmKind = ({
  String file,
  String? picture,
  List<String> sounds,
  bool usual,
});

const _files = {
  'video/mp4': 'MP4',
  'video/quicktime': 'MOV',
  'video/webm': 'WebM',
  'video/x-matroska': 'MKV',
};

const _names = {
  'h264': 'H.264',
  'hevc': 'HEVC',
  'av1': 'AV1',
  'vp8': 'VP8',
  'vp9': 'VP9',
  'mpeg1': 'MPEG-1',
  'mpeg2': 'MPEG-2',
  'mpeg4': 'MPEG-4',
  'vc1': 'VC-1',
  'prores': 'ProRes',
  'aac': 'AAC',
  'mp3': 'MP3',
  'ac3': 'Dolby Digital',
  'eac3': 'Dolby Digital Plus',
  'ac4': 'Dolby AC-4',
  'truehd': 'Dolby TrueHD',
  'dts': 'DTS',
  'opus': 'Opus',
  'vorbis': 'Vorbis',
  'flac': 'FLAC',
  'pcm': 'PCM',
};

String _named(String codec) => _names[codec] ?? codec.toUpperCase();

FilmKind filmKindOf(
  String mediaType,
  String? picture,
  Iterable<String> sounds,
) => (
  file:
      _files[mediaType] ??
      mediaType.split('/').last.split('-').last.toUpperCase(),
  picture: picture == null ? null : _named(picture),
  sounds: {for (final sound in sounds) _named(sound)}.toList(),
  usual:
      const {'video/mp4', 'video/quicktime'}.contains(mediaType) &&
      picture == 'h264' &&
      sounds.every(const {'aac', 'mp3'}.contains),
);
