//! Tests of the table of language names: each way a tag is named by a format, and back.

use super::*;

/// A tag is cut into its parts and written again with the usual case.
#[test]
fn tags_are_cut_and_tidied() {
    let tag = parse("SR_latn_rs").expect("a tag");
    assert_eq!((tag.language.as_str(), tag.script.as_deref(), tag.region.as_deref()), ("sr", Some("Latn"), Some("RS")));
    assert_eq!(tidy("FR-ca"), "fr-CA");
    assert_eq!(tidy("en"), "en");
    assert_eq!(parse(""), None);
    assert_eq!(parse("x-none"), None);
    assert_eq!(tidy("not a tag"), "not a tag");
}

/// `babel` gets the name of the region when there is one, else of the language; a language
/// it has no name for gets none.
#[test]
fn babel_names_follow_the_region() {
    assert_eq!(babel("en-GB"), Some("british"));
    assert_eq!(babel("en-US"), Some("american"));
    assert_eq!(babel("en"), Some("english"));
    assert_eq!(babel("fr-CA"), Some("canadien"));
    // A region the table has no row for takes the language's name.
    assert_eq!(babel("fr-CH"), Some("french"));
    assert_eq!(babel("pt-BR"), Some("brazilian"));
    assert_eq!(babel("pt"), Some("portuguese"));
    assert_eq!(babel("de-AT"), Some("naustrian"));
    assert_eq!(babel("ja"), None);
    assert_eq!(babel(NO_PROOFING), None);
    assert_eq!(babel_or_english(""), Some("english"));
    assert_eq!(babel_or_english("ja"), None);
}

/// Every name `babel` is written with is read back as the tag it came from.
#[test]
fn babel_names_are_read_back() {
    for row in ROWS {
        assert_eq!(from_babel(row.babel).as_deref(), Some(row.tag), "{}", row.babel);
        for alias in row.aliases {
            assert_eq!(from_babel(alias).as_deref(), Some(row.tag), "{alias}");
        }
    }
    assert_eq!(from_babel("UKenglish").as_deref(), Some("en-GB"));
    assert_eq!(from_babel("USenglish").as_deref(), Some("en-US"));
    assert_eq!(from_babel("francais").as_deref(), Some("fr"));
    assert_eq!(from_babel("klingon"), None);
}

/// `polyglossia` names a language and a variant, and the pair is read back.
#[test]
fn polyglossia_names_are_read_back() {
    assert_eq!(from_polyglossia("english", "british").as_deref(), Some("en-GB"));
    assert_eq!(from_polyglossia("german", "swiss").as_deref(), Some("de-CH"));
    assert_eq!(from_polyglossia("french", "").as_deref(), Some("fr"));
    for row in ROWS.iter().filter(|row| row.tag != "en-CA" && row.tag != "fr-CA") {
        assert_eq!(from_polyglossia(row.polyglossia, row.variant).as_deref(), Some(row.tag), "{}", row.tag);
    }
    assert_eq!(from_polyglossia("english", "usmax").as_deref(), Some("en-US"));
    assert_eq!(from_polyglossia("english", "").as_deref(), Some("en"));
    assert_eq!(from_polyglossia("french", "").as_deref(), Some("fr"));
    assert_eq!(from_polyglossia("klingon", ""), None);
}

/// Word and PowerPoint get a region; a language alone gets its usual one.
#[test]
fn office_tags_have_a_region() {
    assert_eq!(office("fr").as_deref(), Some("fr-FR"));
    assert_eq!(office("en").as_deref(), Some("en-US"));
    assert_eq!(office("pt").as_deref(), Some("pt-PT"));
    assert_eq!(office("pt-br").as_deref(), Some("pt-BR"));
    assert_eq!(office("en-GB").as_deref(), Some("en-GB"));
    // A language the table does not know is written as it is.
    assert_eq!(office("ja").as_deref(), Some("ja"));
    assert_eq!(office("sr-Latn").as_deref(), Some("sr-Latn"));
    assert_eq!(office(NO_PROOFING), None);
    assert_eq!(office(""), None);
}

/// A tag read from Office loses the usual region of its language and nothing else.
#[test]
fn office_tags_are_read_without_the_usual_region() {
    assert_eq!(from_office("fr-FR").as_deref(), Some("fr"));
    assert_eq!(from_office("en-US").as_deref(), Some("en"));
    assert_eq!(from_office("en-gb").as_deref(), Some("en-GB"));
    assert_eq!(from_office("fr-CA").as_deref(), Some("fr-CA"));
    assert_eq!(from_office("pt-BR").as_deref(), Some("pt-BR"));
    assert_eq!(from_office("pt-PT").as_deref(), Some("pt"));
    assert_eq!(from_office("ja-JP").as_deref(), Some("ja-JP"));
    assert_eq!(from_office("zxx").as_deref(), Some("zxx"));
    assert_eq!(from_office("x-none"), None);
    // What Office writes for a tag is read back as the same language.
    for tag in ["en", "en-GB", "fr", "fr-CA", "de-AT", "pt", "pt-BR", "ja"] {
        assert!(same(tag, &from_office(&office(tag).expect("a tag")).expect("a tag")), "{tag}");
    }
}

/// Two tags are the same language when only the usual region tells them apart.
#[test]
fn the_usual_region_does_not_make_another_language() {
    assert!(same("en", "en-US"));
    assert!(same("", "en"));
    assert!(same("fr", "fr-FR"));
    assert!(!same("en", "en-GB"));
    assert!(!same("fr", "fr-CA"));
    assert!(!same("en", "fr"));
}
