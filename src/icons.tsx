// The small drawings on the buttons.
const paths: Record<string, React.ReactNode> = {
  run: <path d="M3 6.2h6V3l6 5-6 5V9.8H3z" fill="currentColor" stroke="none" />,
  broken: <><path d="M2.5 6.2H6l-1 3.6H2.5zM8 6.2h1.5V3l5.5 5-5.5 5V9.8H7z" fill="currentColor" stroke="none" /></>,
  pause: <path d="M4 3h3v10H4zM9 3h3v10H9z" fill="currentColor" stroke="none" />,
  stop: <path d="M5.4 2h5.2L14 5.4v5.2L10.6 14H5.4L2 10.6V5.4z" fill="currentColor" stroke="none" />,
  light: <><path d="M5.6 10.2a4 4 0 1 1 4.8 0c-.5.4-.7.8-.7 1.4H6.300c0-.6-.2-1-.7-1.400z" /><path d="M6.500 13.800h3" /></>,
  undo: <path d="M6 3 3 6l3 3M3 6h6.500a3.500 3.500 0 0 1 0 7H6" />,
  redo: <path d="m10 3 3 3-3 3M13 6H6.500a3.500 3.500 0 0 0 0 7H10" />,
  new: <path d="M4 2h5l3 3v9H4zM9 2v3h3" />,
  open: <path d="M2 12.500V4h4l1.500 1.500H13V7M2 12.500 4 7h11l-2 5.500z" />,
  save: <path d="M3 3h8l2 2v8H3zM5.500 3v3.500h5V3M5 13V9h6v4" />,
  panel: <><path d="M2 3h12v10H2zM2 5.500h12" /><path d="M4.500 11a2 2 0 0 1 4 0M10.500 8.500h2M10.500 11h2" /></>,
  diagram: <path d="M2 3h4v4H2zM10 9h4v4h-4zM6 5h2v6h2" />,
  tile: <path d="M2 3h5.200v10H2zM8.800 3H14v10H8.800z" />,
  fit: <path d="M2 5.500V2h3.500M10.500 2H14v3.500M14 10.500V14h-3.500M5.500 14H2v-3.500" />,
  clean: <path d="M13.500 2.500 8.500 7.500M6.500 6.500l3 3M6.500 6.500C4.500 7 3 8.500 2 11.500l2.500 2.500C7.500 13 9 11.500 9.500 9.500M4.500 10l1.500 1.500" />,
  step: <path d="M3 3v10M6 8h7M10 4.500 13.500 8 10 11.500" />,
  cursor: <path d="M4 2l8.500 6.500-4 .6L6.400 13z" fill="currentColor" stroke="none" />,
  select: <><path d="M2 2h2M6 2h2M10 2h2M2 6v2M2 10v2M12 2v2" /><path d="M6 6l8 4-3.400 1L9.500 14.500z" fill="currentColor" stroke="none" /></>,
  wire: <><path d="M4 12h3.500V4H12" /><circle cx="2.800" cy="12" r="1.300" /><circle cx="13.200" cy="4" r="1.300" /></>,
  hand: <path d="M5 9V4.200a1 1 0 0 1 2 0V8 3a1 1 0 0 1 2 0v5-4.300a1 1 0 0 1 2 0V9 5.700a1 1 0 0 1 2 0V10c0 2.500-1.500 4-3.800 4C7 14 6 13 5 11.500L3 8.800a1 1 0 0 1 1.500-1.200L5 8.200" />,
  ask: <><circle cx="8" cy="8" r="6" /><path d="M6.200 6.300a1.900 1.900 0 1 1 2.700 1.800c-.6.300-.9.600-.9 1.300M8 11.300v.2" /></>,
  probe: <><path d="M2.500 13.500 7 9M6 6l4 4M7 5l4 4 2-2a2.800 2.800 0 0 0-4-4z" /></>,
  break: <circle cx="8" cy="8" r="5" fill="#d43030" stroke="none" />,
  palette: <><path d="M5 4V2.500h9V11h-2" /><rect x="2" y="5" width="9" height="9" rx="1.200" /><path d="M2 7.800h9M5 10h.1M8 10h.1M5 12h.1M8 12h.1" /></>,
  grid: <path d="M2.500 2.500h11v11h-11zM6.200 2.500v11M9.800 2.500v11M2.500 6.200h11M2.500 9.800h11" />,
  find: <path d="M7 11.500a4.500 4.500 0 1 0 0-9 4.500 4.500 0 0 0 0 9zM10.300 10.300 14 14" />,
}
export const Icon = ({ name }: { name: string }) => (
  <svg viewBox="0 0 16 16" width="17" height="17" fill="none" stroke="currentColor" strokeWidth="1.400" strokeLinejoin="round" strokeLinecap="round" aria-hidden="true">{paths[name]}</svg>
)
