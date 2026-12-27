pub(crate) const FILM_HISTORY: &[(u64, &[&str])] = &[
    (
        super::FILMS,
        &[
            "INSERT INTO screen_works VALUES('film-1','FILM',NULL,NULL,'The Harbour','the harbour',2020,12,1700008000)",
            "INSERT INTO screen_identifiers VALUES('film-1','imdb','tt0000001'),('film-1','name','the harbour|2020')",
            "INSERT INTO screen_links VALUES('link-1','harbor',NULL,NULL,'film-1','ADAPTATION','admin','CONFIRMED','alice',1700008000),('link-2',NULL,'kavita','series-1','film-1','ABOUT','admin','CONFIRMED',NULL,1700008100)",
            "INSERT INTO video_sources VALUES('video.example',1700008000,1700008200)",
            "INSERT INTO video_items VALUES('video.example','f-1','a','FILM',NULL,NULL,'The Harbour',2020,'',12,NULL),('video.example','t-1','a','CLIP','f-1',NULL,'Trailer',NULL,'',NULL,'TRAILER')",
            "INSERT INTO video_item_identifiers VALUES('video.example','f-1','imdb','tt0000001')",
            "INSERT INTO video_versions VALUES('video.example','t-1','file','folder-2','The Harbour (2020)/trailer.mp4','1:2:3')",
            "INSERT INTO screen_copies VALUES('video.example','f-1','film-1')",
            "INSERT INTO video_access VALUES('alice','video.example','',1700008300)",
        ],
    ),
    (
        super::WATCHING,
        &[
            "INSERT INTO watch_places VALUES('alice','film-1',1200000,7200000,NULL,1,1700009000000,'Tablet')",
            "INSERT INTO watch_history VALUES('play-1','alice','film-1',1700008000000,1700009000000)",
            "INSERT INTO watch_off_tv VALUES('alice','film-1')",
            "INSERT INTO video_sections VALUES('video.example','a','Films')",
            "INSERT INTO video_descriptions VALUES('video.example','f-1','A keeper waits for the tide.','[\"Drama\"]')",
            "INSERT INTO video_pictures VALUES('video.example','f-1','POSTER','folder-2','The Harbour (2020)/poster.jpg','1:2:3')",
            "INSERT INTO video_contents VALUES('video.example','t-1','file',90000,'avc1.640028',1920,1080,'[]','[]')",
        ],
    ),
    (
        super::FILM_SUBTITLES,
        &[
            "INSERT INTO video_subtitles VALUES('video.example','t-1','file',0,'folder-2','The Harbour (2020)/trailer.en.srt','1:2:4','en',NULL,0,1)",
        ],
    ),
];
