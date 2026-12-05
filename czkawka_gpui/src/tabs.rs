//! The tabs of the application: fourteen tools plus Settings, About and Disk Usage.

use czkawka_core::common::model::ToolType;

use crate::common::{
    IntDataBadExtensions, IntDataBadNames, IntDataBigFiles, IntDataBrokenFiles, IntDataDuplicateFiles, IntDataEmptyFiles, IntDataEmptyFolders, IntDataExifRemover,
    IntDataInvalidSymlinks, IntDataSimilarImages, IntDataSimilarMusic, IntDataSimilarVideos, IntDataTemporaryFiles, IntDataVideoOptimizer, SortIdx, StrDataBadExtensions,
    StrDataBadNames, StrDataBigFiles, StrDataBrokenFiles, StrDataDuplicateFiles, StrDataEmptyFiles, StrDataEmptyFolders, StrDataExifRemover, StrDataInvalidSymlinks,
    StrDataSimilarImages, StrDataSimilarMusic, StrDataSimilarVideos, StrDataTemporaryFiles, StrDataVideoOptimizer,
};

/// Every tab, in the order the sidebar shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveTab {
    DuplicateFiles,
    EmptyFolders,
    BigFiles,
    EmptyFiles,
    TemporaryFiles,
    SimilarImages,
    SimilarVideos,
    SimilarMusic,
    InvalidSymlinks,
    BrokenFiles,
    BadExtensions,
    BadNames,
    ExifRemover,
    VideoOptimizer,
    DiskUsage,
    Settings,
    About,
}

pub const ALL_TABS: [ActiveTab; 17] = [
    ActiveTab::DuplicateFiles,
    ActiveTab::EmptyFolders,
    ActiveTab::BigFiles,
    ActiveTab::EmptyFiles,
    ActiveTab::TemporaryFiles,
    ActiveTab::SimilarImages,
    ActiveTab::SimilarVideos,
    ActiveTab::SimilarMusic,
    ActiveTab::InvalidSymlinks,
    ActiveTab::BrokenFiles,
    ActiveTab::BadExtensions,
    ActiveTab::BadNames,
    ActiveTab::ExifRemover,
    ActiveTab::VideoOptimizer,
    ActiveTab::DiskUsage,
    ActiveTab::Settings,
    ActiveTab::About,
];

impl ActiveTab {
    pub fn get_str_int_sort_idx(self, str_idx: i32) -> SortIdx {
        // This not exists in enums, because selection is stored in other field
        if str_idx == 0 {
            return SortIdx::Selection;
        }
        let str_idx = str_idx - 1; // Adjust for selection

        match self {
            Self::EmptyFolders => match StrDataEmptyFolders::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for EmptyFolders")) {
                StrDataEmptyFolders::Name | StrDataEmptyFolders::Path => SortIdx::StrIdx(str_idx),
                StrDataEmptyFolders::ModificationDate => SortIdx::IntIdxPair(IntDataEmptyFolders::ModificationDatePart1 as i32, IntDataEmptyFolders::ModificationDatePart2 as i32),
            },
            Self::EmptyFiles => match StrDataEmptyFiles::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for EmptyFiles")) {
                StrDataEmptyFiles::Name | StrDataEmptyFiles::Path => SortIdx::StrIdx(str_idx),
                StrDataEmptyFiles::ModificationDate => SortIdx::IntIdxPair(IntDataEmptyFiles::ModificationDatePart1 as i32, IntDataEmptyFiles::ModificationDatePart2 as i32),
                StrDataEmptyFiles::Size => SortIdx::IntIdxPair(IntDataEmptyFiles::SizePart1 as i32, IntDataEmptyFiles::SizePart2 as i32),
            },
            Self::SimilarImages => match StrDataSimilarImages::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for SimilarImages")) {
                StrDataSimilarImages::Name | StrDataSimilarImages::Path => SortIdx::StrIdx(str_idx),
                StrDataSimilarImages::Similarity => SortIdx::IntIdx(IntDataSimilarImages::SimilarityValue as i32),
                StrDataSimilarImages::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataSimilarImages::ModificationDatePart1 as i32, IntDataSimilarImages::ModificationDatePart2 as i32)
                }
                StrDataSimilarImages::Size => SortIdx::IntIdxPair(IntDataSimilarImages::SizePart1 as i32, IntDataSimilarImages::SizePart2 as i32),
                StrDataSimilarImages::Resolution => SortIdx::IntIdx(IntDataSimilarImages::PixelCount as i32),
            },
            Self::DuplicateFiles => match StrDataDuplicateFiles::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for DuplicateFiles")) {
                StrDataDuplicateFiles::Name | StrDataDuplicateFiles::Path => SortIdx::StrIdx(str_idx),
                StrDataDuplicateFiles::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataDuplicateFiles::ModificationDatePart1 as i32, IntDataDuplicateFiles::ModificationDatePart2 as i32)
                }
                StrDataDuplicateFiles::Size => SortIdx::IntIdxPair(IntDataDuplicateFiles::SizePart1 as i32, IntDataDuplicateFiles::SizePart2 as i32),
            },
            Self::BigFiles => match StrDataBigFiles::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for BigFiles")) {
                StrDataBigFiles::Name | StrDataBigFiles::Path => SortIdx::StrIdx(str_idx),
                StrDataBigFiles::ModificationDate => SortIdx::IntIdxPair(IntDataBigFiles::ModificationDatePart1 as i32, IntDataBigFiles::ModificationDatePart2 as i32),
                StrDataBigFiles::Size => SortIdx::IntIdxPair(IntDataBigFiles::SizePart1 as i32, IntDataBigFiles::SizePart2 as i32),
            },
            Self::TemporaryFiles => match StrDataTemporaryFiles::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for TemporaryFiles")) {
                StrDataTemporaryFiles::Name | StrDataTemporaryFiles::Path => SortIdx::StrIdx(str_idx),
                StrDataTemporaryFiles::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataTemporaryFiles::ModificationDatePart1 as i32, IntDataTemporaryFiles::ModificationDatePart2 as i32)
                }
                StrDataTemporaryFiles::Size => SortIdx::IntIdxPair(IntDataTemporaryFiles::SizePart1 as i32, IntDataTemporaryFiles::SizePart2 as i32),
            },
            Self::SimilarVideos => match StrDataSimilarVideos::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for SimilarVideos")) {
                StrDataSimilarVideos::Name | StrDataSimilarVideos::Path | StrDataSimilarVideos::Codec | StrDataSimilarVideos::PreviewPath => SortIdx::StrIdx(str_idx),
                StrDataSimilarVideos::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataSimilarVideos::ModificationDatePart1 as i32, IntDataSimilarVideos::ModificationDatePart2 as i32)
                }
                StrDataSimilarVideos::Size => SortIdx::IntIdxPair(IntDataSimilarVideos::SizePart1 as i32, IntDataSimilarVideos::SizePart2 as i32),
                StrDataSimilarVideos::Bitrate => SortIdx::IntIdxPair(IntDataSimilarVideos::BitratePart1 as i32, IntDataSimilarVideos::BitratePart2 as i32),
                StrDataSimilarVideos::Duration => SortIdx::IntIdx(IntDataSimilarVideos::Duration as i32),
                StrDataSimilarVideos::Fps => SortIdx::IntIdx(IntDataSimilarVideos::Fps as i32),
                StrDataSimilarVideos::Dimensions => SortIdx::IntIdx(IntDataSimilarVideos::Dimensions as i32),
            },
            Self::SimilarMusic => match StrDataSimilarMusic::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for SimilarMusic")) {
                StrDataSimilarMusic::Name
                | StrDataSimilarMusic::Path
                | StrDataSimilarMusic::Title
                | StrDataSimilarMusic::Artist
                | StrDataSimilarMusic::Year
                | StrDataSimilarMusic::Bitrate
                | StrDataSimilarMusic::Length
                | StrDataSimilarMusic::Genre => SortIdx::StrIdx(str_idx),
                StrDataSimilarMusic::ModificationDate => SortIdx::IntIdxPair(IntDataSimilarMusic::ModificationDatePart1 as i32, IntDataSimilarMusic::ModificationDatePart2 as i32),
                StrDataSimilarMusic::Size => SortIdx::IntIdxPair(IntDataSimilarMusic::SizePart1 as i32, IntDataSimilarMusic::SizePart2 as i32),
            },
            Self::InvalidSymlinks => match StrDataInvalidSymlinks::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for InvalidSymlinks")) {
                StrDataInvalidSymlinks::SymlinkName | StrDataInvalidSymlinks::SymlinkFolder | StrDataInvalidSymlinks::DestinationPath | StrDataInvalidSymlinks::TypeOfError => {
                    SortIdx::StrIdx(str_idx)
                }
                StrDataInvalidSymlinks::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataInvalidSymlinks::ModificationDatePart1 as i32, IntDataInvalidSymlinks::ModificationDatePart2 as i32)
                }
            },
            Self::BrokenFiles => match StrDataBrokenFiles::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for BrokenFiles")) {
                StrDataBrokenFiles::Name | StrDataBrokenFiles::Path | StrDataBrokenFiles::TypeOfError => SortIdx::StrIdx(str_idx),
                StrDataBrokenFiles::ModificationDate => SortIdx::IntIdxPair(IntDataBrokenFiles::ModificationDatePart1 as i32, IntDataBrokenFiles::ModificationDatePart2 as i32),
                StrDataBrokenFiles::Size => SortIdx::IntIdxPair(IntDataBrokenFiles::SizePart1 as i32, IntDataBrokenFiles::SizePart2 as i32),
            },
            Self::BadExtensions => match StrDataBadExtensions::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for BadExtensions")) {
                StrDataBadExtensions::Name
                | StrDataBadExtensions::Path
                | StrDataBadExtensions::CurrentExtension
                | StrDataBadExtensions::ProperExtensionsGroup
                | StrDataBadExtensions::ProperExtension => SortIdx::StrIdx(str_idx),
            },
            Self::BadNames => match StrDataBadNames::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for BadNames")) {
                StrDataBadNames::Name | StrDataBadNames::Path | StrDataBadNames::NewName => SortIdx::StrIdx(str_idx),
            },
            Self::ExifRemover => match StrDataExifRemover::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for ExifRemover")) {
                StrDataExifRemover::ExifTagsU16 | StrDataExifRemover::ExifGroupsNames | StrDataExifRemover::Name | StrDataExifRemover::Path => SortIdx::StrIdx(str_idx),
                StrDataExifRemover::ModificationDate => SortIdx::IntIdxPair(IntDataExifRemover::ModificationDatePart1 as i32, IntDataExifRemover::ModificationDatePart2 as i32),
                StrDataExifRemover::ExifTags => SortIdx::IntIdx(IntDataExifRemover::ExifTagsCount as i32),
                StrDataExifRemover::Size => SortIdx::IntIdxPair(IntDataExifRemover::SizePart1 as i32, IntDataExifRemover::SizePart2 as i32),
            },
            Self::VideoOptimizer => match StrDataVideoOptimizer::try_from(str_idx as u8).unwrap_or_else(|_| panic!("Invalid str idx {str_idx} for VideoOptimizer")) {
                StrDataVideoOptimizer::Name | StrDataVideoOptimizer::Path | StrDataVideoOptimizer::Codec | StrDataVideoOptimizer::PreviewPath => SortIdx::StrIdx(str_idx),
                StrDataVideoOptimizer::ModificationDate => {
                    SortIdx::IntIdxPair(IntDataVideoOptimizer::ModificationDatePart1 as i32, IntDataVideoOptimizer::ModificationDatePart2 as i32)
                }
                StrDataVideoOptimizer::Size => SortIdx::IntIdxPair(IntDataVideoOptimizer::SizePart1 as i32, IntDataVideoOptimizer::SizePart2 as i32),
                StrDataVideoOptimizer::Dimensions => SortIdx::IntIdx(IntDataVideoOptimizer::PixelCount as i32),
                StrDataVideoOptimizer::NewDimensions => SortIdx::IntIdx(IntDataVideoOptimizer::DiffInPixels as i32),
                StrDataVideoOptimizer::Length => SortIdx::IntIdx(IntDataVideoOptimizer::DurationCentiseconds as i32),
                StrDataVideoOptimizer::Bitrate => SortIdx::IntIdxPair(IntDataVideoOptimizer::BitratePart1 as i32, IntDataVideoOptimizer::BitratePart2 as i32),
            },
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
        }
    }

    // Keep in sync with the table columns of each tool and with its scan function.
    pub fn get_str_path_idx(self) -> usize {
        match self {
            Self::EmptyFolders => StrDataEmptyFolders::Path as usize,
            Self::EmptyFiles => StrDataEmptyFiles::Path as usize,
            Self::SimilarImages => StrDataSimilarImages::Path as usize,
            Self::DuplicateFiles => StrDataDuplicateFiles::Path as usize,
            Self::BigFiles => StrDataBigFiles::Path as usize,
            Self::TemporaryFiles => StrDataTemporaryFiles::Path as usize,
            Self::SimilarVideos => StrDataSimilarVideos::Path as usize,
            Self::SimilarMusic => StrDataSimilarMusic::Path as usize,
            Self::InvalidSymlinks => StrDataInvalidSymlinks::SymlinkFolder as usize,
            Self::BrokenFiles => StrDataBrokenFiles::Path as usize,
            Self::BadExtensions => StrDataBadExtensions::Path as usize,
            Self::BadNames => StrDataBadNames::Path as usize,
            Self::ExifRemover => StrDataExifRemover::Path as usize,
            Self::VideoOptimizer => StrDataVideoOptimizer::Path as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
        }
    }

    pub fn get_str_name_idx(self) -> usize {
        match self {
            Self::EmptyFolders => StrDataEmptyFolders::Name as usize,
            Self::EmptyFiles => StrDataEmptyFiles::Name as usize,
            Self::SimilarImages => StrDataSimilarImages::Name as usize,
            Self::DuplicateFiles => StrDataDuplicateFiles::Name as usize,
            Self::BigFiles => StrDataBigFiles::Name as usize,
            Self::TemporaryFiles => StrDataTemporaryFiles::Name as usize,
            Self::SimilarVideos => StrDataSimilarVideos::Name as usize,
            Self::SimilarMusic => StrDataSimilarMusic::Name as usize,
            Self::InvalidSymlinks => StrDataInvalidSymlinks::SymlinkName as usize,
            Self::BrokenFiles => StrDataBrokenFiles::Name as usize,
            Self::BadExtensions => StrDataBadExtensions::Name as usize,
            Self::BadNames => StrDataBadNames::Name as usize,
            Self::ExifRemover => StrDataExifRemover::Name as usize,
            Self::VideoOptimizer => StrDataVideoOptimizer::Name as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
        }
    }

    pub fn get_str_proper_extension(self) -> usize {
        match self {
            Self::BadExtensions => StrDataBadExtensions::ProperExtension as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get proper extension from this tab"),
        }
    }
    pub fn get_int_modification_date_idx(self) -> usize {
        match self {
            Self::EmptyFiles => IntDataEmptyFiles::ModificationDatePart1 as usize,
            Self::EmptyFolders => IntDataEmptyFolders::ModificationDatePart1 as usize,
            Self::SimilarImages => IntDataSimilarImages::ModificationDatePart1 as usize,
            Self::DuplicateFiles => IntDataDuplicateFiles::ModificationDatePart1 as usize,
            Self::BigFiles => IntDataBigFiles::ModificationDatePart1 as usize,
            Self::TemporaryFiles => IntDataTemporaryFiles::ModificationDatePart1 as usize,
            Self::SimilarVideos => IntDataSimilarVideos::ModificationDatePart1 as usize,
            Self::SimilarMusic => IntDataSimilarMusic::ModificationDatePart1 as usize,
            Self::InvalidSymlinks => IntDataInvalidSymlinks::ModificationDatePart1 as usize,
            Self::BrokenFiles => IntDataBrokenFiles::ModificationDatePart1 as usize,
            Self::BadExtensions => IntDataBadExtensions::ModificationDatePart1 as usize,
            Self::BadNames => IntDataBadNames::ModificationDatePart1 as usize,
            Self::ExifRemover => IntDataExifRemover::ModificationDatePart1 as usize,
            Self::VideoOptimizer => IntDataVideoOptimizer::ModificationDatePart1 as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
        }
    }
    pub fn get_int_size_opt_idx(self) -> Option<usize> {
        let res = match self {
            Self::EmptyFiles => IntDataEmptyFiles::SizePart1 as usize,
            Self::SimilarImages => IntDataSimilarImages::SizePart1 as usize,
            Self::DuplicateFiles => IntDataDuplicateFiles::SizePart1 as usize,
            Self::BigFiles => IntDataBigFiles::SizePart1 as usize,
            Self::SimilarVideos => IntDataSimilarVideos::SizePart1 as usize,
            Self::SimilarMusic => IntDataSimilarMusic::SizePart1 as usize,
            Self::BrokenFiles => IntDataBrokenFiles::SizePart1 as usize,
            Self::TemporaryFiles => IntDataTemporaryFiles::SizePart1 as usize,
            Self::BadExtensions => IntDataBadExtensions::SizePart1 as usize,
            Self::BadNames => IntDataBadNames::SizePart1 as usize,
            Self::ExifRemover => IntDataExifRemover::SizePart1 as usize,
            Self::VideoOptimizer => IntDataVideoOptimizer::SizePart1 as usize,
            Self::Settings | Self::About | Self::DiskUsage | Self::EmptyFolders | Self::InvalidSymlinks => return None,
        };
        Some(res)
    }
    pub fn get_int_size_idx(self) -> usize {
        self.get_int_size_opt_idx().unwrap_or_else(|| panic!("Unable to get size index for tab: {self:?}"))
    }
    pub fn get_int_width_idx(self) -> usize {
        match self {
            Self::SimilarImages => IntDataSimilarImages::Width as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get height from this tab"),
        }
    }

    pub fn get_int_height_idx(self) -> usize {
        match self {
            Self::SimilarImages => IntDataSimilarImages::Height as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get height from this tab"),
        }
    }

    pub fn get_int_pixel_count_idx(self) -> usize {
        match self {
            Self::SimilarImages => IntDataSimilarImages::PixelCount as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get total pixel count from this tab"),
        }
    }

    pub fn get_str_video_codec_idx(self) -> usize {
        match self {
            Self::SimilarVideos => StrDataSimilarVideos::Codec as usize,
            Self::VideoOptimizer => StrDataVideoOptimizer::Codec as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get video codec from this tab"),
        }
    }

    pub fn get_exif_tag_names_idx(self) -> usize {
        match self {
            Self::ExifRemover => StrDataExifRemover::ExifTags as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get exif tag names from this tab"),
        }
    }

    pub fn get_exif_tag_groups_idx(self) -> usize {
        match self {
            Self::ExifRemover => StrDataExifRemover::ExifGroupsNames as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get exif tag groups from this tab"),
        }
    }

    pub fn get_exif_tag_u16_idx(self) -> usize {
        match self {
            Self::ExifRemover => StrDataExifRemover::ExifTagsU16 as usize,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
            _ => panic!("Unable to get exif tag u16 from this tab"),
        }
    }

    pub fn get_is_header_mode(self) -> bool {
        match self {
            Self::EmptyFolders
            | Self::EmptyFiles
            | Self::BrokenFiles
            | Self::BigFiles
            | Self::TemporaryFiles
            | Self::InvalidSymlinks
            | Self::BadExtensions
            | Self::BadNames
            | Self::ExifRemover
            | Self::VideoOptimizer => false,
            Self::SimilarImages | Self::DuplicateFiles | Self::SimilarVideos | Self::SimilarMusic => true,
            Self::Settings | Self::About | Self::DiskUsage => panic!("Button should be disabled"),
        }
    }

    /// The tab that shows a core tool, or `None` for tools without a tab of their own.
    pub fn from_tool_type(tool: ToolType) -> Option<Self> {
        match tool {
            ToolType::Duplicate => Some(Self::DuplicateFiles),
            ToolType::EmptyFolders => Some(Self::EmptyFolders),
            ToolType::EmptyFiles => Some(Self::EmptyFiles),
            ToolType::InvalidSymlinks => Some(Self::InvalidSymlinks),
            ToolType::BrokenFiles => Some(Self::BrokenFiles),
            ToolType::BadExtensions => Some(Self::BadExtensions),
            ToolType::BadNames => Some(Self::BadNames),
            ToolType::BigFile => Some(Self::BigFiles),
            ToolType::SameMusic => Some(Self::SimilarMusic),
            ToolType::SimilarImages => Some(Self::SimilarImages),
            ToolType::SimilarVideos => Some(Self::SimilarVideos),
            ToolType::TemporaryFiles => Some(Self::TemporaryFiles),
            ToolType::ExifRemover => Some(Self::ExifRemover),
            ToolType::VideoOptimizer => Some(Self::VideoOptimizer),
            ToolType::DiskUsage | ToolType::None => None,
        }
    }
}
