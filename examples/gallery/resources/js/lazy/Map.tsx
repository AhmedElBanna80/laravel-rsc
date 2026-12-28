export default function Map({ zoom }: { zoom: number }) {
  return <p className="map">Map of {window.innerWidth > 0 ? zoom : 0}</p>;
}
