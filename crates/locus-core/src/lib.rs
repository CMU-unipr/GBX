//! Locus core: parsing, indexing and querying of annotated genomes.
//!
//! Supported inputs: GenBank (multi-record), EMBL, GFF3 (+ embedded FASTA)
//! and FASTA, optionally gzip-compressed.

pub mod api;
pub mod bam;
pub mod codons;
pub mod dbfiles;
pub mod edit;
pub mod embl;
pub mod fasta;
pub mod feature_table;
pub mod genbank;
pub mod gff;
pub mod glm;
pub mod homology;
pub mod index;
pub mod io;
pub mod location;
pub mod model;
pub mod predict;
pub mod primer;
pub mod rbridge;
pub mod search;
pub mod seq;
pub mod thermo;
pub mod tracks;
pub mod transcripts;

pub use api::State;
pub use io::{load_bytes, load_path};
pub use model::{Feature, Format, Genome, Location, Record, Span, Strand};
